//! `client.renderer.LevelRenderer`: the world's blocks in a frame, in the order `GameRenderer.renderLevel` draws them,
//! with the particles at their places (WP18) and the entities, the block entities, the cracks and the outline (WP17,
//! in [`entities`]).
//!
//! Java's renderer listened to its level (`LevelListener`) and read the camera entity and the options from the game.
//! Here the level is passed to each call that reads it, the camera comes as a [`TerrainCamera`], and the options as
//! [`TerrainOptions`]; the caller tells it of changed blocks ([`LevelRenderer::tile_changed`] and the rest).
//!
//! The client's frame is [`crate::game_renderer::GameRenderer::render_level`], which calls these in Java's order:
//! 1. [`LevelRenderer::prepare_frame`], before anything of the frame is drawn (the shadow map included);
//! 2. the sky;
//! 3. for each eye, [`LevelRenderer::render_solid`], the entities, [`LevelRenderer::render_particles`],
//!    [`LevelRenderer::render_translucent`], the outline and the cracks;
//! 4. the weather, the clouds and the hand.
//!
//! [`LevelRenderer::render_level`] and [`LevelRenderer::render_level_with`] draw step 3 without the entities, for the
//! examples and tests that draw terrain alone.

use crate::culling::{Culler, Frustum, FrustumCuller};
use crate::gpu::frame_profiler::{CHUNK_UPDATE, CULL, PARTICLES, TERRAIN, TRANSLUCENT};
use crate::gpu::state::BlendFunc;
use crate::gpu::{RenderSystem, SceneTarget};
use crate::light::{LightVolume, WorldLight, item_lighting};
use crate::particle::{NoParticles, ParticleLayers};
use crate::terrain::block_icons::{self, BlockIcons};
use crate::terrain::block_renderer::MeshSettings;
use crate::terrain::terrain_renderer::TerrainRenderer;
use crate::texture::stitcher::StitcherError;
use crate::textures::{AtlasKind, Textures};
use pc_core::mth;
use pc_world::block::blocks;
use pc_world::level::Level;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

mod entities;
pub use entities::{DESTROY_STAGES, ShadowCasters, register_destroy_stages};

/// The options the terrain is drawn with, as `Options` has them (WP13 brings the options themselves).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TerrainOptions {
    /// 0 far to 3 tiny.
    pub view_distance: i32,
    pub fancy_graphics: bool,
    /// Smooth lighting.
    pub ambient_occlusion: bool,
    pub anaglyph_3d: bool,
    /// How long a section takes to fade in, in seconds; 0 for not at all.
    pub chunk_fade: f32,
}

impl Default for TerrainOptions {
    /// The game's defaults.
    fn default() -> Self {
        Self { view_distance: 0, fancy_graphics: true, ambient_occlusion: true, anaglyph_3d: false, chunk_fade: 0.75 }
    }
}

impl TerrainOptions {
    /// How blocks look with these options.
    pub fn mesh_settings(&self) -> MeshSettings {
        MeshSettings { fancy: self.fancy_graphics, smooth: self.ambient_occlusion, anaglyph: self.anaglyph_3d }
    }
}

/// Where the camera is, for the terrain.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TerrainCamera {
    /// The camera entity's place this tick (`x`, `y`, `z`): the grid of sections follows it, and what changes near it
    /// is built at once.
    pub pos: [f64; 3],
    /// Its place at the partial tick (`xOld + (x - xOld) * a`), which the frustum and the sections' offsets are
    /// reckoned from.
    pub at: [f64; 3],
}

impl TerrainCamera {
    /// A camera standing still at x, y, z.
    pub fn still(x: f64, y: f64, z: f64) -> Self {
        Self { pos: [x, y, z], at: [x, y, z] }
    }
}

/// See the module docs.
pub struct LevelRenderer {
    terrain: TerrainRenderer,
    has_level: bool,
    options: TerrainOptions,
    last_view_distance: i32,
    /// Set when the block atlas is stitched again: the meshes hold its texture coordinates.
    atlas_reloaded: Arc<AtomicBool>,
    /// Set when the grid must be made again before the next frame.
    all_changed: bool,
    /// `destroyProgress`: how far the block being dug is broken, 0 to 1, for its cracks. The game mode sets it (WP13).
    pub destroy_progress: f32,
    /// `noEntityRenderFrames`: frames left, after the grid is made, before entities are drawn.
    no_entity_render_frames: i32,
    /// WP19: `totalEntities`, `renderedEntities` and `culledEntities` of the last frame, for the debug screen.
    entity_counts: (i32, i32, i32),
    /// WP16: the light round the camera, which changed blocks are read into again (`lightVolume`).
    light_volume: LightVolume,
}

impl LevelRenderer {
    /// A renderer with no level yet. Registers the blocks' icons on the block atlas, and listens for it being stitched
    /// again; the atlas is to be (re)loaded after this.
    pub fn new(textures: &mut Textures, options: TerrainOptions) -> Self {
        Self::with_threads(textures, options, crate::terrain::terrain_builder::default_threads())
    }

    /// As [`LevelRenderer::new`], building on so many threads.
    pub fn with_threads(textures: &mut Textures, options: TerrainOptions, threads: usize) -> Self {
        let atlas = textures.atlas_mut(AtlasKind::Blocks);
        atlas.add_registrar(block_icons::register_block_icons);
        atlas.add_registrar(register_destroy_stages);
        let atlas_reloaded = Arc::new(AtomicBool::new(true));
        let flag = atlas_reloaded.clone();
        atlas.add_reload_listener(move || flag.store(true, Ordering::Release));
        let icons = Arc::new(BlockIcons::from_atlas(textures.get_block_atlas()));
        Self {
            terrain: TerrainRenderer::with_threads(icons, options.mesh_settings(), threads),
            has_level: false,
            options,
            last_view_distance: -1,
            atlas_reloaded,
            all_changed: false,
            destroy_progress: 0.0,
            no_entity_render_frames: 2,
            entity_counts: (0, 0, 0),
            light_volume: LightVolume::new(),
        }
    }

    /// WP16: the light round the camera (`lightVolume`), which the frame brings up to date before drawing
    /// ([`LightVolume::update`]) and the falling blocks' renderer lights them by (it is their `FallingCover`).
    pub fn light_volume(&self) -> &LightVolume {
        &self.light_volume
    }

    pub fn light_volume_mut(&mut self) -> &mut LightVolume {
        &mut self.light_volume
    }

    /// The terrain's renderer, for tests that look inside it.
    pub fn terrain(&self) -> &TerrainRenderer {
        &self.terrain
    }

    pub fn terrain_mut(&mut self) -> &mut TerrainRenderer {
        &mut self.terrain
    }

    pub fn options(&self) -> TerrainOptions {
        self.options
    }

    /// Draws with these options from the next frame. A change of the graphics, smooth lighting, anaglyph or the view
    /// distance builds every section again, as the options screen made the game do.
    pub fn set_options(&mut self, options: TerrainOptions) {
        if options.mesh_settings() != self.options.mesh_settings() {
            self.all_changed = true;
        }
        self.options = options;
    }

    /// Draws another level from now on, or none (`setLevel`). Every section is built again, round the camera.
    pub fn set_level(
        &mut self,
        rs: &RenderSystem,
        textures: &Textures,
        level: Option<&Level>,
        camera: Option<[f64; 3]>,
    ) {
        self.has_level = level.is_some();
        // WP16: the light volume starts over for the new level (lightVolume.setLevel).
        self.light_volume.set_level();
        self.terrain.set_counter(rs.profiler.chunk_counter());
        self.terrain.set_level(level);
        if self.has_level {
            self.all_changed(rs, textures, camera);
        }
    }

    /// Builds every section again, in a grid for the view distance: when the view distance, the graphics or the
    /// textures change (`allChanged`). The grid is placed round the camera, if one is given.
    pub fn all_changed(&mut self, rs: &RenderSystem, textures: &Textures, camera: Option<[f64; 3]>) {
        self.all_changed = false;
        if self.atlas_reloaded.swap(false, Ordering::AcqRel) || self.terrain.settings() != self.options.mesh_settings()
        {
            let icons = Arc::new(BlockIcons::from_atlas(textures.get_block_atlas()));
            self.terrain.set_look(icons, self.options.mesh_settings());
        }
        self.last_view_distance = self.options.view_distance;
        self.no_entity_render_frames = 2;
        let camera = if self.has_level { camera } else { None };
        self.terrain.all_changed(rs, self.last_view_distance, camera);
    }

    /// How far the terrain surely reaches from the camera in every direction, in blocks.
    pub fn get_terrain_reach(&self) -> f32 {
        self.terrain.get_terrain_reach()
    }

    // ------------------------------------------------------------------------------------------------ the frame

    /// Readies the terrain for a frame, before anything of it is drawn, the shadow map included: what changed since
    /// (the atlas, the options) is built again; the fade clock moves on (`advanceFades`); and the sections marked urgent
    /// are built (`rebuildUrgentChunks`).
    pub fn prepare_frame(&mut self, rs: &RenderSystem, textures: &Textures, level: &Level, camera: &TerrainCamera) {
        if !self.has_level {
            return;
        }
        let reloaded = self.atlas_reloaded.load(Ordering::Acquire);
        if self.all_changed || reloaded || self.options.view_distance != self.last_view_distance {
            self.all_changed(rs, textures, Some(camera.pos));
        }
        self.terrain.begin_frame();
        self.terrain.advance_fades(self.options.chunk_fade);
        self.terrain.build_urgent(level);
    }

    /// The world's part of a frame through one eye (0 or 1 with anaglyph, else 0), as `GameRenderer.renderLevel` has it
    /// between the sky and the clouds: which sections are in view; the frame's building, on the first eye; the solid
    /// blocks; what fades in, over a copy of what settled; and the water and ice, blended. Call with the scene target
    /// begun, the camera and the fog set up, as [`crate::sky::frame::SkyFrame::begin`] leaves them. Returns how many
    /// sections of solid blocks were drawn.
    #[allow(clippy::too_many_arguments)]
    pub fn render_level(
        &mut self,
        rs: &mut RenderSystem,
        scene: &mut SceneTarget,
        textures: &mut Textures,
        level: &Level,
        camera: &TerrainCamera,
        eye: usize,
    ) -> Result<usize, StitcherError> {
        self.render_level_with(rs, scene, textures, level, camera, eye, &mut NoParticles)
    }

    /// [`LevelRenderer::render_level`] with the frame's particles (WP18), drawn at their places: the lit ones where the
    /// entities go, the rest before the water, and the soft ones over it. No entities: the game's frame is
    /// [`crate::game_renderer::GameRenderer`]'s, which draws them between the same steps.
    #[allow(clippy::too_many_arguments)]
    pub fn render_level_with(
        &mut self,
        rs: &mut RenderSystem,
        scene: &mut SceneTarget,
        textures: &mut Textures,
        level: &Level,
        camera: &TerrainCamera,
        eye: usize,
        particles: &mut dyn ParticleLayers,
    ) -> Result<usize, StitcherError> {
        let drawn = self.render_solid(rs, scene, textures, level, camera, eye)?;
        rs.set_smooth_light(true);
        item_lighting::turn_on(rs);
        particles.render_lit(rs, textures, level)?;
        item_lighting::turn_off(rs);
        self.render_particles(rs, textures, level, particles)?;
        rs.set_smooth_light(false);
        self.render_translucent(rs, textures, level, camera, eye, particles)?;
        Ok(drawn)
    }

    /// The first part of [`LevelRenderer::render_level`]: the sections in view, the frame's building and the solid
    /// blocks. The entities and the lit particles go after it, with the item lights on and smooth light
    /// (`renderEntities`, `particleEngine.renderLit`), then [`LevelRenderer::render_particles`].
    #[allow(clippy::too_many_arguments)]
    pub fn render_solid(
        &mut self,
        rs: &mut RenderSystem,
        scene: &mut SceneTarget,
        textures: &mut Textures,
        level: &Level,
        camera: &TerrainCamera,
        eye: usize,
    ) -> Result<usize, StitcherError> {
        if !self.has_level || !self.terrain.has_grid() {
            return Ok(0);
        }
        let [x, y, z] = camera.at;
        rs.begin_section(CULL);
        let mut frustum = FrustumCuller::new(Frustum::of(rs));
        frustum.prepare(x, y, z);
        self.cull(rs, &frustum, camera);
        rs.end_section(CULL);
        if eye == 0 {
            rs.begin_section(CHUNK_UPDATE);
            self.update_dirty_chunks(level, camera);
            rs.end_section(CHUNK_UPDATE);
        }

        rs.begin_section(TERRAIN);
        rs.enable_fog();
        textures.bind_block_atlas(rs)?;
        rs.disable_lighting();
        WorldLight::turn_on(rs);
        rs.alpha_threshold(textures.block_cutout());
        let drawn = self.render(rs, 0, camera);
        if self.is_fading() {
            // What has settled is drawn: what is new to the view fades in over it.
            scene.copy_behind(rs);
            self.render_fading(rs);
        }
        rs.alpha_threshold(0.1);
        rs.end_section(TERRAIN);
        Ok(drawn)
    }

    /// The particles that face the camera, after the entities and before the water (`particleEngine.render`). Under
    /// water the cracks and the outline come next, then smooth light off.
    pub fn render_particles(
        &mut self,
        rs: &mut RenderSystem,
        textures: &mut Textures,
        level: &Level,
        particles: &mut dyn ParticleLayers,
    ) -> Result<(), StitcherError> {
        if !self.has_level || !self.terrain.has_grid() {
            return Ok(());
        }
        rs.begin_section(PARTICLES);
        // setupFog(0): what has no normal of its own is lit from all round.
        rs.normal(0.0, 0.0, 0.0);
        rs.color(1.0, 1.0, 1.0, 1.0);
        particles.render(rs, textures, level)?;
        rs.end_section(PARTICLES);
        Ok(())
    }

    /// The last part of [`LevelRenderer::render_level`]: the water and ice, blended, and the soft particles over them.
    pub fn render_translucent(
        &mut self,
        rs: &mut RenderSystem,
        textures: &mut Textures,
        level: &Level,
        camera: &TerrainCamera,
        eye: usize,
        particles: &mut dyn ParticleLayers,
    ) -> Result<(), StitcherError> {
        if !self.has_level || !self.terrain.has_grid() {
            return Ok(());
        }

        rs.begin_section(TRANSLUCENT);
        rs.blend_func(BlendFunc::ALPHA);
        rs.enable_blend();
        rs.disable_cull();
        textures.bind_block_atlas(rs)?;
        if self.options.fancy_graphics {
            // Fancy water is drawn twice: its depth first, then its colour where it is nearest.
            rs.color_mask(false, false, false, false);
            let visible = self.render(rs, 1, camera);
            if self.options.anaglyph_3d {
                if eye == 0 {
                    rs.color_mask(false, true, true, true);
                } else {
                    rs.color_mask(true, false, false, true);
                }
            } else {
                rs.color_mask(true, true, true, true);
            }
            if visible > 0 {
                self.render_same_as_last(rs, 1);
            }
        } else {
            self.render(rs, 1, camera);
        }
        // The soft particles, the smoke and the dust and the falling leaves that thin away as they go, over the water.
        rs.set_smooth_light(true);
        particles.render_soft(rs, textures, level)?;
        rs.set_smooth_light(false);
        rs.depth_mask(true);
        rs.enable_cull();
        rs.disable_blend();
        rs.end_section(TRANSLUCENT);
        // The crack and the outline are drawn over the world as they are, not lit (worldLight.turnOff()), and so are
        // the clouds after them. The cracks and the outline over the block looked at (`render_hit`,
        // `render_hit_outline`) are the caller's next.
        WorldLight::turn_off(rs);
        Ok(())
    }

    /// Works out which sections are in view this frame, for the camera at its place at the partial tick.
    pub fn cull(&mut self, rs: &RenderSystem, culler: &dyn Culler, camera: &TerrainCamera) {
        self.terrain.cull(rs, culler, camera.at);
    }

    /// The frame's building: what finished is put on the graphics card, what changed near the camera is built at once,
    /// and the rest handed to the builder threads (`updateDirtyChunks`).
    pub fn update_dirty_chunks(&mut self, level: &Level, camera: &TerrainCamera) -> bool {
        let [x, y, z] = camera.pos;
        self.terrain.update(level, x, y, z);
        true
    }

    /// Draws a layer of the world's blocks in view (0 solid, 1 water and ice); returns how many sections it drew.
    pub fn render(&mut self, rs: &mut RenderSystem, layer: usize, camera: &TerrainCamera) -> usize {
        let [px, py, pz] = camera.pos;
        self.terrain.follow(px, py, pz);
        rs.disable_lighting();
        rs.set_terrain(true);
        let [x, y, z] = camera.at;
        let count = self.terrain.render(rs, layer, x, y, z);
        rs.set_terrain(false);
        count
    }

    /// Whether anything is fading in this frame: then a copy of the picture is to be kept once the solid blocks that
    /// have settled are drawn, for what fades in to fade in over, before [`LevelRenderer::render_fading`].
    pub fn is_fading(&self) -> bool {
        self.terrain.is_fading()
    }

    /// Draws the solid blocks of the sections in view fading in, which the last solid pass left out; returns how many.
    pub fn render_fading(&mut self, rs: &mut RenderSystem) -> usize {
        rs.set_terrain(true);
        let count = self.terrain.render_fading(rs);
        rs.set_terrain(false);
        count
    }

    /// Draws the sections the last [`LevelRenderer::render`] drew again.
    pub fn render_same_as_last(&mut self, rs: &mut RenderSystem, layer: usize) {
        rs.set_terrain(true);
        self.terrain.render_same_as_last(rs, layer);
        rs.set_terrain(false);
    }

    /// What casts shadows into the sun's map (`renderShadowCasters`), with the map's matrices current: the solid
    /// blocks of every section in the shadow-casting box, then, given `casters`, the entities within `reach` of x, y,
    /// z and the block entities in the box, faded in with their sections. Returns how many sections it drew.
    #[allow(clippy::too_many_arguments)]
    pub fn render_shadow_casters(
        &mut self,
        rs: &mut RenderSystem,
        textures: &mut Textures,
        culler: &dyn Culler,
        x: f64,
        y: f64,
        z: f64,
        reach: f32,
        a: f32,
        casters: Option<&mut ShadowCasters<'_>>,
    ) -> Result<usize, StitcherError> {
        if !self.terrain.has_grid() || !self.has_level {
            return Ok(0);
        }
        textures.bind_block_atlas(rs)?;
        rs.set_terrain(true);
        let drawn = self.terrain.render_shadow(rs, culler, x, y, z);
        rs.set_terrain(false);
        if let Some(casters) = casters {
            self.render_entity_shadow_casters(rs, textures, casters, culler, (x, y, z), reach, a);
        }
        Ok(drawn)
    }

    /// Finishes every fade at once: for pictures of the view settled.
    pub fn settle_fades(&mut self) {
        self.terrain.settle_fades();
    }

    // ------------------------------------------------------------------------------------------------ changes

    /// The blocks from x0, y0, z0 to x1, y1, z1 changed in a way that shows: their sections are built again.
    pub fn set_dirty(&mut self, x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32) {
        self.terrain.mark_dirty(x0, y0, z0, x1, y1, z1, false);
    }

    /// A block changed (`tileChanged`): its section and those of the blocks round it are built again.
    pub fn tile_changed(&mut self, x: i32, y: i32, z: i32) {
        self.light_volume.blocks_changed(x, y, z, x, y, z);
        self.set_dirty(x - 1, y - 1, z - 1, x + 1, y + 1, z + 1);
    }

    /// The blocks from x0, y0, z0 to x1, y1, z1 changed (`setTilesDirty`).
    pub fn set_tiles_dirty(&mut self, x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32) {
        self.light_volume.blocks_changed(x0, y0, z0, x1, y1, z1);
        self.set_dirty(x0 - 1, y0 - 1, z0 - 1, x1 + 1, y1 + 1, z1 + 1);
    }

    /// A falling block came or went at x, y, z (`entityAdded` and `entityRemoved` of a `FallingTile`, by
    /// `rebuildAround`): the sections round it, and round the open places under it down to a block that stops light,
    /// are built before the next frame, as their light changes with it.
    pub fn falling_block_moved(&mut self, level: &Level, x: f64, y: f64, z: f64) {
        if !self.terrain.has_grid() || !self.has_level {
            return;
        }
        let (x, y, z) = (mth::floor_f64(x), mth::floor_f64(y), mth::floor_f64(z));
        let mut bottom = y;
        while bottom > 0 && !stops_light(level.get_tile(x, bottom - 1, z)) {
            bottom -= 1;
        }
        self.terrain.mark_dirty(x - 1, bottom - 1, z - 1, x + 1, y + 1, z + 1, true);
    }

    /// Frees every section's meshes, to give memory back (`deleteChunks`).
    pub fn delete_chunks(&mut self) {
        self.terrain.delete_all();
    }

    // ------------------------------------------------------------------------------------------------ the test harness

    /// Sections waiting to be built or being built; with `visible_only`, only those inside the last culled view.
    pub fn count_dirty_chunks(&self, visible_only: bool) -> usize {
        self.terrain.count_dirty(visible_only)
    }

    /// Builds dirty sections on this thread, nearest the camera first, until none are left or the deadline passes:
    /// with `visible_only`, only those inside the last culled view. Returns how many were built.
    pub fn rebuild_dirty_chunks(
        &mut self,
        level: &Level,
        camera: &TerrainCamera,
        deadline: Instant,
        visible_only: bool,
    ) -> usize {
        self.terrain.rebuild_dirty(level, camera.pos, deadline, visible_only)
    }

    /// "C: drawn/total. F: out of view, E: empty".
    pub fn gather_stats1(&self) -> String {
        self.terrain.gather_stats()
    }

    /// WP19: `gatherStats2`, the entities drawn last frame: "E: drawn/total. B: culled, I: invisible". b1.7.3 never
    /// counted any culled, so B is 0.
    pub fn gather_stats2(&self) -> String {
        let (total, rendered, culled) = self.entity_counts;
        format!("E: {rendered}/{total}. B: {culled}, I: {}", total - culled - rendered)
    }

    /// What building and keeping the terrain costs, for the debug screen.
    pub fn gather_terrain_stats(&self) -> String {
        self.terrain.gather_build_stats()
    }
}

/// `LightVolume.stopsLight`: whether a block takes all light passing through it.
fn stops_light(id: i32) -> bool {
    blocks().light_block[(id & 255) as usize] >= 15
}
