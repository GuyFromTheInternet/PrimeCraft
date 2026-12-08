//! `LevelRenderer`'s entity half (WP17): the entities and block entities of a frame, and their part of the sun's
//! shadow map; the cracks over the block being dug and the outline round the block looked at.

use super::LevelRenderer;
use crate::block_entity::{BlockEntityRenderDispatcher, view_of};
use crate::culling::Culler;
use crate::entity::{EntityOptions, EntityRenderDispatcher, Frame};
use crate::font::Font;
use crate::gpu::{Mode, RenderSystem};
use crate::sky::WorldLightColor;
use crate::terrain::block_renderer::BlockRenderer;
use crate::tesselator::Tesselator;
use crate::texture::IconRegister;
use pc_core::phys::HitResult;
use pc_core::{Aabb, Vec3, mth};
use pc_world::block::{Block, Icon, blocks};
use pc_world::entity::{Entity, EntityKind};
use pc_world::ids::block as block_ids;
use pc_world::level::{Level, LevelSource};

/// `destroyStages`: the cracks, from a block just struck to one about to break.
pub const DESTROY_STAGES: [&str; 10] = [
    "destroy_stage_0",
    "destroy_stage_1",
    "destroy_stage_2",
    "destroy_stage_3",
    "destroy_stage_4",
    "destroy_stage_5",
    "destroy_stage_6",
    "destroy_stage_7",
    "destroy_stage_8",
    "destroy_stage_9",
];

/// What the entities and block entities are drawn with into the sun's shadow map, after the terrain
/// ([`LevelRenderer::render_shadow_casters`]): a [`Frame`] but for the render system and the textures, which the
/// shadow pass has, and the camera's mob with the options it is seen with.
pub struct ShadowCasters<'a> {
    pub t: &'a mut Tesselator,
    pub level: &'a Level,
    pub font: &'a Font,
    pub light: &'a dyn WorldLightColor,
    pub entities: &'a mut EntityRenderDispatcher,
    pub block_entities: &'a mut BlockEntityRenderDispatcher,
    pub camera: &'a dyn Entity,
    pub options: EntityOptions,
}

/// The block atlas's registrar for [`DESTROY_STAGES`].
pub fn register_destroy_stages(register: &mut dyn IconRegister) {
    for name in DESTROY_STAGES {
        register.register_icon(name);
    }
}

impl LevelRenderer {
    /// `renderEntities(cam, culler, a)`: the level's lightning, then each entity in view (not the camera's own, seen
    /// from its eyes), faded in with the section it is in, then the block entities of the sections drawn. Call with
    /// the frame's camera current, the item lights on and smooth light set, as `renderLevel` has them. Falling blocks
    /// are lit by the light volume, whatever cover `frame` has.
    #[allow(clippy::too_many_arguments)]
    pub fn render_entities(
        &mut self,
        frame: &mut Frame<'_>,
        entities: &mut EntityRenderDispatcher,
        block_entities: &mut BlockEntityRenderDispatcher,
        camera: &dyn Entity,
        options: EntityOptions,
        culler: &dyn Culler,
        a: f32,
    ) {
        let level = frame.level;
        block_entities.prepare(camera, a);
        entities.prepare(level, frame.textures, camera, options, a);
        if self.no_entity_render_frames > 0 {
            self.no_entity_render_frames -= 1;
            return;
        }
        let b = camera.base();
        let ad = a as f64;
        let (x_off, y_off, z_off) =
            (b.x_old + (b.x - b.x_old) * ad, b.y_old + (b.y - b.y_old) * ad, b.z_old + (b.z - b.z_old) * ad);
        entities.camera.x_off = x_off;
        entities.camera.y_off = y_off;
        entities.camera.z_off = z_off;
        block_entities.x_off = x_off;
        block_entities.y_off = y_off;
        block_entities.z_off = z_off;
        let cam = mob_pos(camera, a);
        let this = &*self;
        let frame = &mut frame.with_cover(Some(&this.light_volume));
        // WP19: the debug screen's counts (`totalEntities`, `renderedEntities`; nothing ever counted `culledEntities`).
        let total = level.entities.order.len() as i32;
        let mut rendered = 0;

        for e in &level.level_entities {
            rendered += 1;
            if should_render(e.as_ref(), cam) {
                entities.render(frame, e.as_ref(), a);
            }
        }

        let camera_id = b.id;
        let camera_shown = options.third_person_view || camera.as_mob().is_some_and(|m| m.is_sleeping());
        for &id in &level.entities.order {
            let Some(entity) = level.entities.get(id) else { continue };
            let eb = entity.base();
            if should_render(entity, cam)
                && (eb.always_visible || culler.is_visible(&eb.bb))
                && (id != camera_id || camera_shown)
            {
                let y = mth::floor_f64(eb.y).clamp(0, 127);
                let fade = this.terrain.fade_at(eb.x, eb.y, eb.z);
                if fade > 0.0 && level.has_chunk_at(mth::floor_f64(eb.x), y, mth::floor_f64(eb.z)) {
                    rendered += 1;
                    frame.rs.set_fade(fade);
                    entities.render(frame, entity, a);
                }
            }
        }

        this.render_block_entities(frame, entities, block_entities, None, a);
        frame.rs.set_fade(1.0);
        self.entity_counts = (total, rendered, 0);
    }

    /// The entities' and block entities' part of the shadow map (`renderShadowCasters` after the terrain), for the
    /// camera at x, y, z: each within `reach` of it, in the light's box and faded in, but fireballs (lights, not things
    /// in the way) and the camera's own mob seen from its eyes. [`LevelRenderer::render_shadow_casters`] calls it in
    /// the shadow pass, with the shadow map's matrices current.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_entity_shadow_casters(
        &self,
        rs: &mut RenderSystem,
        textures: &mut crate::textures::Textures,
        casters: &mut ShadowCasters<'_>,
        culler: &dyn Culler,
        (x, y, z): (f64, f64, f64),
        reach: f32,
        a: f32,
    ) {
        if !self.terrain.has_grid() || !self.has_level || self.no_entity_render_frames > 0 {
            return;
        }
        let (level, camera, options) = (casters.level, casters.camera, casters.options);
        let (font, light) = (casters.font, casters.light);
        let frame = &mut Frame { rs, textures, t: &mut *casters.t, level, font, light, cover: None };
        let entities = &mut *casters.entities;
        let block_entities = &mut *casters.block_entities;
        block_entities.prepare(camera, a);
        entities.prepare(level, frame.textures, camera, options, a);
        entities.camera.x_off = x;
        entities.camera.y_off = y;
        entities.camera.z_off = z;
        block_entities.x_off = x;
        block_entities.y_off = y;
        block_entities.z_off = z;
        let reach_sqr = reach as f64 * reach as f64;
        let camera_id = camera.base().id;
        let camera_shown = options.third_person_view || camera.as_mob().is_some_and(|m| m.is_sleeping());
        for &id in &level.entities.order {
            let Some(e) = level.entities.get(id) else { continue };
            let eb = e.base();
            let (dx, dz) = (eb.x - x, eb.z - z);
            if dx * dx + dz * dz > reach_sqr || e.kind() == EntityKind::Fireball || !culler.is_visible(&eb.bb) {
                continue;
            }
            if id == camera_id && !camera_shown {
                continue;
            }
            let ey = mth::floor_f64(eb.bb.y0).clamp(0, 127);
            let fade = self.terrain.fade_at(eb.x, eb.y, eb.z);
            if fade > 0.0 && level.has_chunk_at(mth::floor_f64(eb.x), ey, mth::floor_f64(eb.z)) {
                frame.rs.set_fade(fade);
                entities.render(frame, e, a);
            }
        }
        self.render_block_entities(frame, entities, block_entities, Some(culler), a);
        frame.rs.set_fade(1.0);
    }

    /// The block entities of the sections drawn (`renderableTileEntities`), each faded in with its section; with a
    /// culler, only those whose block is in its view.
    fn render_block_entities(
        &self,
        frame: &mut Frame<'_>,
        entities: &mut EntityRenderDispatcher,
        block_entities: &mut BlockEntityRenderDispatcher,
        culler: Option<&dyn Culler>,
        a: f32,
    ) {
        let level = frame.level;
        for [x, y, z] in self.terrain.block_entities() {
            let fade = self.terrain.fade_at(x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5);
            if fade <= 0.0 {
                continue;
            }
            let block = Aabb::new(x as f64, y as f64, z as f64, (x + 1) as f64, (y + 1) as f64, (z + 1) as f64);
            if culler.is_some_and(|c| !c.is_visible(&block)) {
                continue;
            }
            let Some(te) = level.get_tile_entity(x, y, z) else { continue };
            let Some(view) = view_of(te) else { continue };
            frame.rs.set_fade(fade);
            block_entities.render_view(frame, entities, &view, x, y, z, a);
        }
    }

    /// `renderHit(camera, h, 0, item, a)`: the cracks over the block `target` names, as far as
    /// [`LevelRenderer::destroy_progress`] has got, drawn over it multiplied into the picture. `now_ms` is the clock
    /// (`System.currentTimeMillis()`), which the colour left current pulses with.
    pub fn render_hit(&mut self, frame: &mut Frame<'_>, camera: &dyn Entity, target: &HitResult, now_ms: i64, a: f32) {
        let rs = &mut *frame.rs;
        rs.enable_blend();
        rs.enable_alpha_test();
        rs.blend_func_gl(770, 1);
        rs.color(1.0, 1.0, 1.0, (mth::sin(now_ms as f32 / 100.0) * 0.2 + 0.4) * 0.5);
        if self.destroy_progress > 0.0 {
            // Java's hit result for an entity left the block at 0, 0, 0.
            let (hx, hy, hz) = match *target {
                HitResult::Tile { x, y, z, .. } => (x, y, z),
                HitResult::Entity { .. } => (0, 0, 0),
            };
            rs.blend_func_gl(774, 768);
            if let Err(e) = frame.textures.bind_block_atlas(rs) {
                tracing::warn!("cannot bind the block atlas: {e}");
            }
            rs.color(1.0, 1.0, 1.0, 0.5);
            rs.push_matrix();
            let level = frame.level;
            let tile_id = level.get_tile(hx, hy, hz);
            let tile: &dyn Block = if tile_id > 0 {
                blocks().get(tile_id).unwrap_or_else(|| blocks().block(block_ids::ROCK))
            } else {
                blocks().block(block_ids::ROCK)
            };
            rs.disable_alpha_test();
            rs.polygon_offset(-3.0, -3.0);
            rs.enable_polygon_offset();
            let b = camera.base();
            let ad = a as f64;
            let xo = b.x_old + (b.x - b.x_old) * ad;
            let yo = b.y_old + (b.y - b.y_old) * ad;
            let zo = b.z_old + (b.z - b.z_old) * ad;
            rs.enable_alpha_test();
            let icons = self.terrain.icons().clone();
            let settings = self.terrain.settings();
            let mut renderer = BlockRenderer::new(level, &icons, settings, frame.t);
            renderer.t.begin();
            renderer.t.offset(-xo, -yo, -zo);
            renderer.t.no_color();
            let stages = DESTROY_STAGES.len() as i32;
            let stage = ((self.destroy_progress * stages as f32) as i32).min(stages - 1);
            renderer.tesselate_in_world_fixed(tile, hx, hy, hz, Icon::new(DESTROY_STAGES[stage as usize]));
            let t = renderer.t;
            t.end(frame.rs);
            t.offset(0.0, 0.0, 0.0);
            let rs = &mut *frame.rs;
            rs.disable_alpha_test();
            rs.polygon_offset(0.0, 0.0);
            rs.disable_polygon_offset();
            rs.enable_alpha_test();
            rs.depth_mask(true);
            rs.pop_matrix();
        }
        frame.rs.disable_blend();
        frame.rs.disable_alpha_test();
    }

    /// `renderHitOutline(player, h, 0, item, a)`: a thin dark line round the shape of the block looked at.
    pub fn render_hit_outline(&mut self, frame: &mut Frame<'_>, player: &dyn Entity, target: &HitResult, a: f32) {
        let HitResult::Tile { x, y, z, .. } = *target else { return };
        let rs = &mut *frame.rs;
        rs.enable_blend();
        rs.blend_func_gl(770, 771);
        rs.color(0.0, 0.0, 0.0, 0.4);
        rs.line_width(2.0);
        rs.disable_texture();
        rs.depth_mask(false);
        let ss = 0.002f32 as f64;
        let level = frame.level;
        let tile_id = level.get_tile(x, y, z);
        if let Some(tile) = blocks().get(tile_id).filter(|_| tile_id > 0) {
            let b = player.base();
            let ad = a as f64;
            let xo = b.x_old + (b.x - b.x_old) * ad;
            let yo = b.y_old + (b.y - b.y_old) * ad;
            let zo = b.z_old + (b.z - b.z_old) * ad;
            let bb = tile.get_tile_aabb(level, x, y, z).grow(ss, ss, ss).moved(-xo, -yo, -zo);
            render_box(frame, &bb);
        }
        let rs = &mut *frame.rs;
        rs.depth_mask(true);
        rs.enable_texture();
        rs.disable_blend();
    }
}

/// `Entity.shouldRender(c)`.
fn should_render(e: &dyn Entity, c: Vec3) -> bool {
    e.should_render_at_sqr_distance(e.base().should_render_distance(c))
}

/// `Mob.getPos(a)`: where the camera's mob is at the partial tick, from its last place (`xo`).
fn mob_pos(e: &dyn Entity, a: f32) -> Vec3 {
    let b = e.base();
    if a == 1.0 {
        return Vec3::new(b.x, b.y, b.z);
    }
    let ad = a as f64;
    Vec3::new(b.xo + (b.x - b.xo) * ad, b.yo + (b.y - b.yo) * ad, b.zo + (b.z - b.zo) * ad)
}

/// `render(AABB)`: a box's edges, as two loops and four lines.
fn render_box(frame: &mut Frame<'_>, b: &Aabb) {
    let t = &mut *frame.t;
    t.begin_mode(Mode::LineStrip);
    t.vertex(b.x0, b.y0, b.z0);
    t.vertex(b.x1, b.y0, b.z0);
    t.vertex(b.x1, b.y0, b.z1);
    t.vertex(b.x0, b.y0, b.z1);
    t.vertex(b.x0, b.y0, b.z0);
    t.end(frame.rs);
    t.begin_mode(Mode::LineStrip);
    t.vertex(b.x0, b.y1, b.z0);
    t.vertex(b.x1, b.y1, b.z0);
    t.vertex(b.x1, b.y1, b.z1);
    t.vertex(b.x0, b.y1, b.z1);
    t.vertex(b.x0, b.y1, b.z0);
    t.end(frame.rs);
    t.begin_mode(Mode::Lines);
    t.vertex(b.x0, b.y0, b.z0);
    t.vertex(b.x0, b.y1, b.z0);
    t.vertex(b.x1, b.y0, b.z0);
    t.vertex(b.x1, b.y1, b.z0);
    t.vertex(b.x1, b.y0, b.z1);
    t.vertex(b.x1, b.y1, b.z1);
    t.vertex(b.x0, b.y0, b.z1);
    t.vertex(b.x0, b.y1, b.z1);
    t.end(frame.rs);
}
