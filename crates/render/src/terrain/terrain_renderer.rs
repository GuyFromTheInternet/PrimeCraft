//! `client.renderer.terrain.TerrainRenderer`: the world's blocks, drawn. A grid of sections round the camera, each
//! built into meshes from a copy of the world on threads of their own ([`TerrainBuilder`]), the meshes kept in pages on
//! the graphics card ([`TerrainBuffer`]), and each pass drawn with a call a page.
//!
//! A section first built at the place it covers fades in there, rather than appearing out of nowhere: over the Chunk
//! Fade option's time, eased in and out, over what was behind it, with what stands in it ([`TerrainRenderer::fade_at`])
//! and its shadow. One built near the camera shows at once, and one built again (a block changed) shows the change at
//! once.
//!
//! The view is the one the game always had: as many sections across as the view distance needs round the camera, and
//! the world's height. The grid holding them is [`MARGIN`] sections wider on every side and wraps round as the camera
//! moves, each slot of it covering the one place of the grid's span that falls to it; the span moves only when the view
//! would leave it, and then only as far as it must. Sections beyond the view keep their meshes for when it comes back,
//! but are not drawn, built or waited for.
//!
//! What is built where and when:
//! - a section within 16 blocks of the camera that changed, and one marked urgent (round a falling block), is built at
//!   once on the game thread, before the frame is drawn, so what the player does shows in the very next frame;
//! - everything else is built on the builder threads, what is in view before what is not, nearest first; the copies of
//!   the world they work from are taken on the game thread, a few milliseconds' worth a frame, and their meshes put on
//!   the card as they come back.
//!
//! A section keeps drawing its old meshes until new ones arrive. The level is not kept: what needs it takes it.
//!
//! Java kept the blocks' look in statics (fancy graphics, smooth lighting, anaglyph) and copies of the blocks per
//! thread (`TileCopies`); here the renderer holds the [`MeshSettings`] and the block icons, and a generation counts
//! their changes, so builds made with old ones are thrown away. Block entities with renderers of their own
//! ([`crate::block_entity`]) are drawn by the level renderer: this one notes where they are in each section
//! ([`TerrainRenderer::block_entities`]).

use super::biome_cache::BiomeCache;
use super::block_icons::BlockIcons;
use super::block_renderer::MeshSettings;
use super::quad_slicer::{self, QuadSlicer};
use super::section_mesh::{LAYERS, SectionMesh};
use super::section_mesher::SectionMesher;
use super::section_snapshot::SectionSnapshot;
use super::section_visibility;
use super::terrain_buffer::TerrainBuffer;
use super::terrain_builder::{self, Task, TerrainBuilder};
use super::terrain_section::TerrainSection;
use crate::culling::Culler;
use crate::gpu::frame_profiler::ChunkCounter;
use crate::gpu::matrix;
use crate::gpu::pipelines::RenderSystem;
use crate::gpu::state::DrawState;
use glam::Mat4;
use pc_core::mth;
use pc_world::block::blocks;
use pc_world::level::{Level, LevelSource};
use std::sync::Arc;
use std::time::Instant;

/// How long a frame may spend copying the world for the builders, in nanoseconds; at least one copy is always taken.
const CAPTURE_BUDGET: u64 = 2_000_000;
/// How many finished builds a frame puts on the card at most.
const UPLOADS_PER_FRAME: usize = 96;
/// A changed section whose middle is this close to the camera (squared, in blocks) is built at once: 16 blocks.
const NEAR: f32 = 256.0;
/// How many sections the grid keeps beyond the view on every side.
pub const MARGIN: i32 = 2;

/// The sections drawn across the view for a render distance (0 far to 3 tiny): b1.7.3's `64 << (3 - distance)`
/// blocks, at most 400, in sections of 16, and one more.
pub fn view_sections(view_distance: i32) -> i32 {
    (64 << (3 - view_distance)).min(400) / 16 + 1
}

/// How many chunks the drawn sections reach from the camera's chunk, the farthest way (13 far, 9 normal, 5 short,
/// 3 tiny): what a singleplayer server must send round the player for the view to be full.
pub fn view_radius_chunks(view_distance: i32) -> i32 {
    (view_sections(view_distance) + 1) / 2
}
/// How many vertices of solid blocks to make room for, for each section of the view, when a grid is made: a view of
/// forest and hills needs some 1530 a section (and water little). More is made as needed.
const SOLID_VERTICES_PER_SECTION: u64 = 1536;
const WATER_VERTICES_PER_SECTION: u64 = 64;
/// How far behind the plane of a group's nearest face the eye must be for the group to be left out, in blocks: a
/// margin for rounding, far wider than it needs to be and far narrower than a block.
const BEHIND: f32 = 1.0 / 64.0;
/// A section first built nearer the camera than this (squared, from its middle: some 28 blocks) shows at once rather
/// than fading in: the ground under the player's feet must not fade in.
const FADE_NEAR: f32 = 768.0;
/// How far a section's faces may reach beyond it, in blocks, for telling whether any of them crosses the shadow
/// map's near plane: none reaches out more than one.
const REACH_BEYOND: f32 = 2.0;
// The way each face looks, as sections: down, up, north, south, west, east.
const FACE_X: [i32; 6] = [0, 0, 0, 0, -1, 1];
const FACE_Y: [i32; 6] = [-1, 1, 0, 0, 0, 0];
const FACE_Z: [i32; 6] = [0, 0, -1, 1, 0, 0];
const ALL_FACES: u32 = (1 << section_visibility::FACES) - 1;
/// Where the game thread's share of building goes, for the benchmark.
const SPENT: [&str; 6] = ["follow", "collect", "near", "copy", "block entities", "loading"];

/// See the module docs.
pub struct TerrainRenderer {
    /// Whether the world's pass, and the shadow map's, leave out the groups of faces that cannot show in them; off,
    /// they draw every face, for tests that the pictures are the same either way.
    pub face_culling: bool,
    pub shadow_culling: bool,
    /// Whether the world's pass leaves out the sections that nothing can be seen of from the eye (see
    /// [`TerrainRenderer::cull`]); off, it goes by the frustum alone.
    pub occlusion_culling: bool,
    /// Whether the shadow map's pass keeps the faces edge on to the light: kept, the pass draws the very same map as
    /// with every face.
    pub shadow_edge_on: bool,
    /// Sections built since [`TerrainRenderer::take_updates`], for the frames-per-second line.
    updates: u32,

    // The occlusion search.
    searches: i32,
    layer: Vec<usize>,
    next_layer: Vec<usize>,
    reached_sections: usize,

    // Fading in, timed by a clock of its own, in nanoseconds, which runs with the frames' time unless held.
    fade_clock: i64,
    fade_clock_read: Option<Instant>,
    fade_nanos: i64,
    fade_held: bool,
    fading_sections: usize,
    fading: Vec<usize>,
    fading_at: [f64; 3],
    fading_faces: bool,

    has_level: bool,
    biomes: Option<Arc<BiomeCache>>,
    buffer: Option<TerrainBuffer>,
    builder: TerrainBuilder,
    /// The frame profiler's count of sections built, which the builders and this thread add to.
    counter: Option<Arc<ChunkCounter>>,
    mesher: SectionMesher,
    slicer: QuadSlicer,
    icons: Arc<BlockIcons>,
    settings: MeshSettings,
    /// Counts changes of the icons and settings: what was built before the last is thrown away.
    generation: u32,
    eye: [f32; 4],
    shadow_light: [f32; 3],
    shadow_sections_cut: usize,
    sections: Vec<TerrainSection>,
    /// Counts the grids made: builds still running when the grid was replaced come back carrying an old count.
    epoch: u32,
    /// The sections nearest the camera first, sorted again when the camera has moved 4 blocks.
    sorted: Vec<usize>,
    view_sections: i32,
    grid_sections: i32,
    y_sections: i32,
    window_x: i32,
    window_z: i32,
    view_x: i32,
    view_z: i32,
    placed: bool,
    sorted_at: [f64; 3],
    /// What the last draw of each layer drew, for drawing it again.
    last_drawn_layer: i32,
    // For the debug screen.
    total_sections: usize,
    rendered_sections: usize,
    offscreen_sections: usize,
    empty_sections: usize,
    shadow_sections: usize,
    failures: usize,
    spent: [u64; 6],
    times: [u32; 6],
}

/// Sections' corners relative to a camera, as floats that add up exactly. The camera's place is split into whole
/// blocks and a fraction kept to 1/4096 of a block, so each corner is exact in a float well past the view distance,
/// and a vertex on the shared edge of two sections comes out the same to the bit from either: no cracks between them.
#[derive(Clone, Copy)]
struct Offsets {
    xi: i64,
    yi: i64,
    zi: i64,
    xf: f64,
    yf: f64,
    zf: f64,
}

impl Offsets {
    fn new(x: f64, y: f64, z: f64) -> Self {
        let (xi, yi, zi) = (x.floor() as i64, y.floor() as i64, z.floor() as i64);
        Self {
            xi,
            yi,
            zi,
            xf: ((x - xi as f64) * 4096.0).floor() / 4096.0,
            yf: ((y - yi as f64) * 4096.0).floor() / 4096.0,
            zf: ((z - zi as f64) * 4096.0).floor() / 4096.0,
        }
    }

    fn x(&self, sx: i32) -> f32 {
        ((sx as i64 - self.xi) as f64 - self.xf) as f32
    }

    fn y(&self, sy: i32) -> f32 {
        ((sy as i64 - self.yi) as f64 - self.yf) as f32
    }

    fn z(&self, sz: i32) -> f32 {
        ((sz as i64 - self.zi) as f64 - self.zf) as f32
    }
}

impl TerrainRenderer {
    pub fn new(icons: Arc<BlockIcons>, settings: MeshSettings) -> Self {
        Self::with_threads(icons, settings, terrain_builder::default_threads())
    }

    pub fn with_threads(icons: Arc<BlockIcons>, settings: MeshSettings, threads: usize) -> Self {
        Self {
            face_culling: true,
            shadow_culling: true,
            occlusion_culling: true,
            shadow_edge_on: true,
            updates: 0,
            searches: 0,
            layer: Vec::with_capacity(512),
            next_layer: Vec::with_capacity(512),
            reached_sections: 0,
            fade_clock: 0,
            fade_clock_read: None,
            fade_nanos: 0,
            fade_held: false,
            fading_sections: 0,
            fading: Vec::new(),
            fading_at: [0.0; 3],
            fading_faces: false,
            has_level: false,
            biomes: None,
            buffer: None,
            builder: TerrainBuilder::new(threads),
            counter: None,
            mesher: SectionMesher::new(),
            slicer: QuadSlicer::new(),
            icons,
            settings,
            generation: 0,
            eye: [0.0; 4],
            shadow_light: [0.0; 3],
            shadow_sections_cut: 0,
            sections: Vec::new(),
            epoch: 0,
            sorted: Vec::new(),
            view_sections: 0,
            grid_sections: 0,
            y_sections: 0,
            window_x: 0,
            window_z: 0,
            view_x: 0,
            view_z: 0,
            placed: false,
            sorted_at: [-9999.0; 3],
            last_drawn_layer: -1,
            total_sections: 0,
            rendered_sections: 0,
            offscreen_sections: 0,
            empty_sections: 0,
            shadow_sections: 0,
            failures: 0,
            spent: [0; 6],
            times: [0; 6],
        }
    }

    /// The builder threads, for the profiler's chunk counter.
    pub fn builder(&self) -> &TerrainBuilder {
        &self.builder
    }

    /// Counts each section built, here and on the builder threads, in the frame profiler's chunk counter.
    pub fn set_counter(&mut self, counter: Arc<ChunkCounter>) {
        self.builder.set_counter(counter.clone());
        self.counter = Some(counter);
    }

    pub fn settings(&self) -> MeshSettings {
        self.settings
    }

    /// The block atlas's coordinates the sections are built with.
    pub fn icons(&self) -> &Arc<BlockIcons> {
        &self.icons
    }

    /// Draws blocks with these settings and icons from now on; [`TerrainRenderer::all_changed`] must follow.
    pub fn set_look(&mut self, icons: Arc<BlockIcons>, settings: MeshSettings) {
        self.icons = icons;
        self.settings = settings;
        self.generation = self.generation.wrapping_add(1);
    }

    /// Draws another level from now on, or none; [`TerrainRenderer::all_changed`] must follow before drawing.
    pub fn set_level(&mut self, level: Option<&Level>) {
        self.has_level = level.is_some();
        self.biomes = level.map(|l| Arc::new(BiomeCache::new(l.get_biome_source().clone())));
        self.clear();
    }

    /// Starts afresh with a grid for the view distance (0 far to 3 tiny), every section to be built again: when the
    /// world, the view distance, the graphics or the block textures change. The grid is placed round the camera, or
    /// where the game first placed it without one.
    pub fn all_changed(&mut self, rs: &RenderSystem, view_distance: i32, camera: Option<[f64; 3]>) {
        self.generation = self.generation.wrapping_add(1);
        self.clear();
        if !self.has_level {
            return;
        }
        self.view_sections = view_sections(view_distance);
        self.grid_sections = self.view_sections + 2 * MARGIN;
        self.y_sections = 8;
        let count = (self.grid_sections * self.y_sections * self.grid_sections) as usize;
        let buffer = self.buffer.get_or_insert_with(|| TerrainBuffer::new(&rs.device, &rs.queue));
        // Room on the card for the view, made now.
        let view_count = (self.view_sections * self.y_sections * self.view_sections) as u64;
        buffer.reserve(0, view_count * SOLID_VERTICES_PER_SECTION);
        buffer.reserve(1, view_count * WATER_VERTICES_PER_SECTION);
        self.sections = (0..count).map(TerrainSection::new).collect();
        self.sorted = (0..count).collect();
        self.placed = false;
        self.sorted_at = [-9999.0; 3];
        match camera {
            Some([x, y, z]) => self.follow(x, y, z),
            None => {
                let c = self.view_sections * 8 + 8;
                self.place(c, 0, c);
            }
        }
    }

    /// Lets go of every section's meshes and every build in flight.
    fn clear(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        for task in self.builder.drain_queued() {
            self.discard(task);
        }
        while let Some(task) = self.builder.poll() {
            self.discard(task);
        }
        for i in 0..self.sections.len() {
            self.free_geometry(i);
        }
        self.sections.clear();
        self.sorted.clear();
    }

    fn discard(&mut self, mut task: Task) {
        if let Some(mesh) = task.mesh.take() {
            self.builder.recycle_mesh(mesh);
        }
        if let Some(snapshot) = task.snapshot.take() {
            self.builder.recycle(snapshot);
        }
    }

    /// Gives back everything on the graphics card.
    pub fn delete_all(&mut self) {
        self.clear();
        self.buffer = None;
    }

    pub fn has_grid(&self) -> bool {
        !self.sections.is_empty()
    }

    /// How far the terrain surely reaches from the camera in every direction, in blocks: half the width of the grid,
    /// less 8 blocks because it moves a whole section at a time, and 4 more that the camera can go before it follows.
    pub fn get_terrain_reach(&self) -> f32 {
        (self.view_sections * 8 - 12).max(16) as f32
    }

    // ------------------------------------------------------------------------------------------------ following the camera

    /// Moves the grid round the camera if it has gone 4 blocks since, and sorts the sections nearest first again.
    pub fn follow(&mut self, x: f64, y: f64, z: f64) {
        if self.sections.is_empty() {
            return;
        }
        let [xs, ys, zs] = self.sorted_at;
        let (dx, dy, dz) = (x - xs, y - ys, z - zs);
        if dx * dx + dy * dy + dz * dz <= 16.0 {
            return;
        }
        self.sorted_at = [x, y, z];
        self.place(mth::floor_f64(x), mth::floor_f64(y), mth::floor_f64(z));
        for s in &mut self.sections {
            s.distance = s.distance_to_sqr(x, y, z);
        }
        let sections = &self.sections;
        // A stable sort, as Java's sort of objects is.
        self.sorted.sort_by(|&a, &b| sections[a].distance.total_cmp(&sections[b].distance));
        // Builds queued for where the camera was are in the wrong order now: their sections queue again.
        for mut task in self.builder.drain_queued() {
            let s = &mut self.sections[task.section];
            if task.epoch == self.epoch && s.building == task.version {
                s.building = -1;
                s.dirty = true;
            }
            if let Some(snapshot) = task.snapshot.take() {
                self.builder.recycle(snapshot);
            }
        }
    }

    /// Places the view round the camera at block x, y, z as the game placed its grid (the sections from half the
    /// view's width before the camera, less 8 blocks, on), moves the grid's span as little as keeps the view in it, and
    /// each slot of the grid to the place of the span that falls to it.
    fn place(&mut self, xc: i32, _yc: i32, zc: i32) {
        let v = self.view_sections;
        let g = self.grid_sections;
        let vx = (xc - 8 - v * 8 + 15).div_euclid(16);
        let vz = (zc - 8 - v * 8 + 15).div_euclid(16);
        if !self.placed {
            self.placed = true;
            self.window_x = vx - MARGIN;
            self.window_z = vz - MARGIN;
        } else {
            self.window_x = vx.min(self.window_x.max(vx + v - g));
            self.window_z = vz.min(self.window_z.max(vz + v - g));
        }
        self.view_x = vx;
        self.view_z = vz;
        for gx in 0..g {
            let sx = self.window_x + (gx - self.window_x).rem_euclid(g);
            let in_x = sx >= vx && sx < vx + v;
            for gz in 0..g {
                let sz = self.window_z + (gz - self.window_z).rem_euclid(g);
                let inside = in_x && sz >= vz && sz < vz + v;
                for y in 0..self.y_sections {
                    let i = ((gz * self.y_sections + y) * g + gx) as usize;
                    if !self.sections[i].is_at(sx * 16, y * 16, sz * 16) {
                        self.free_geometry(i);
                        self.sections[i].block_entities.clear();
                        self.sections[i].move_to(sx * 16, y * 16, sz * 16);
                    }
                    let s = &mut self.sections[i];
                    if s.in_range != inside {
                        s.in_range = inside;
                        if !inside {
                            s.visible = false;
                        }
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------------------------------------------ changes

    /// The blocks from x0, y0, z0 to x1, y1, z1 (inclusive) changed: the sections holding them are built again; with
    /// `urgent`, before the next frame wherever they are.
    #[allow(clippy::too_many_arguments)]
    pub fn mark_dirty(&mut self, x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32, urgent: bool) {
        if self.sections.is_empty() {
            return;
        }
        let sx0 = x0.div_euclid(16);
        let sy0 = y0.div_euclid(16).max(0);
        let sz0 = z0.div_euclid(16);
        let sx1 = x1.div_euclid(16);
        let sy1 = y1.div_euclid(16).min(self.y_sections - 1);
        let sz1 = z1.div_euclid(16);
        let g = self.grid_sections;
        for sx in sx0..=sx1 {
            let gx = sx.rem_euclid(g);
            for sz in sz0..=sz1 {
                let gz = sz.rem_euclid(g);
                for sy in sy0..=sy1 {
                    let s = &mut self.sections[((gz * self.y_sections + sy) * g + gx) as usize];
                    // Only the slot that covers that place now: another place's change is nothing to it.
                    if s.is_at(sx * 16, sy * 16, sz * 16) {
                        s.mark_dirty();
                        if urgent {
                            s.urgent = true;
                        }
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------------------------------------------ building

    /// The frame's building: puts finished builds on the card, builds at once what changed near the camera, and hands
    /// the builders more, as far as the frame's budget goes. The camera is at x, y, z.
    pub fn update(&mut self, level: &Level, x: f64, y: f64, z: f64) {
        if self.sections.is_empty() || !self.has_level {
            return;
        }
        let t0 = Instant::now();
        self.follow(x, y, z);
        let t1 = Instant::now();
        self.collect(UPLOADS_PER_FRAME);
        let t2 = Instant::now();
        // What changed near the camera shows in the next frame: built now, on this thread.
        for k in 0..self.sorted.len() {
            let i = self.sorted[k];
            let s = &self.sections[i];
            // Sorted when the camera was up to 4 blocks away from here: (16 + 4 + 1) squared and more is never near.
            if s.distance > 450.0 {
                break;
            }
            if s.dirty && s.in_range && s.distance_to_sqr(x, y, z) <= NEAR {
                self.build_now(level, i);
                self.times[2] += 1;
            }
        }
        let t3 = Instant::now();
        self.schedule(level);
        self.spent[0] += (t1 - t0).as_nanos() as u64;
        self.spent[1] += (t2 - t1).as_nanos() as u64;
        self.spent[2] += (t3 - t2).as_nanos() as u64;
        self.spent[3] += t3.elapsed().as_nanos() as u64;
    }

    /// Builds now, on this thread, every section marked urgent: before anything of the frame is drawn.
    pub fn build_urgent(&mut self, level: &Level) {
        if self.sections.is_empty() || !self.has_level {
            return;
        }
        for i in 0..self.sections.len() {
            let s = &self.sections[i];
            if s.urgent && s.dirty && s.in_range {
                self.build_now(level, i);
            }
        }
    }

    /// Puts up to `max` finished builds on the card.
    fn collect(&mut self, max: usize) {
        for _ in 0..max {
            let Some(mut task) = self.builder.poll() else { break };
            self.times[1] += 1;
            if task.epoch != self.epoch || self.sections.is_empty() {
                // Built for a grid since replaced: its section is gone.
                self.discard(task);
                continue;
            }
            let i = task.section;
            let s = &mut self.sections[i];
            // Versions only grow, a move included, so this build is the one in flight exactly when they match.
            if s.building == task.version {
                s.building = -1;
            }
            if let Some(failure) = &task.failure {
                self.failures += 1;
                tracing::error!("building the section at {} {} {} failed: {failure}", task.x, task.y, task.z);
                // Built again later, as if changed.
                if s.is_at(task.x, task.y, task.z) {
                    s.mark_dirty();
                }
                self.discard(task);
                continue;
            }
            let mesh = task.mesh.take().expect("a build that did not fail has a mesh");
            let current =
                s.is_at(task.x, task.y, task.z) && mesh.generation == self.generation && task.version >= s.applied;
            if current {
                let block_entities = std::mem::take(&mut task.block_entities);
                self.apply(i, &mesh, block_entities, task.version);
            }
            self.builder.recycle_mesh(mesh);
        }
    }

    /// Hands the builders the sections waiting to be built, in view before out of view, nearest first. Copying the
    /// world round a section whose chunks are not all there yet: one such section a frame (Java's level loaded or
    /// generated them there; here they are simply missing, and the section builds again when they come).
    fn schedule(&mut self, level: &Level) {
        let room = (self.builder.threads() * 3) as isize - self.builder.in_flight() as isize;
        if room <= 0 {
            return;
        }
        let mut room = room as usize;
        let deadline = Instant::now() + std::time::Duration::from_nanos(CAPTURE_BUDGET);
        let mut any = false;
        let mut loaded = false;
        for pass in 0..2 {
            for k in 0..self.sorted.len() {
                let i = self.sorted[k];
                let s = &self.sections[i];
                if !s.dirty || s.building >= 0 || !s.in_range || s.visible != (pass == 0) {
                    continue;
                }
                if room == 0 || any && Instant::now() > deadline {
                    return;
                }
                let loads = !chunks_loaded(level, s);
                if loads {
                    if loaded {
                        continue;
                    }
                    loaded = true;
                }
                let start = Instant::now();
                self.submit(level, i);
                room -= 1;
                self.times[3] += 1;
                if loads {
                    self.spent[5] += start.elapsed().as_nanos() as u64;
                    self.times[5] += 1;
                }
                any = true;
            }
        }
    }

    fn capture(&mut self, level: &Level, i: usize) -> (Box<SectionSnapshot>, Vec<[i32; 3]>) {
        let biomes = self.biomes.as_ref().expect("a level's biomes");
        let (x, y, z) = (self.sections[i].x, self.sections[i].y, self.sections[i].z);
        let mut snapshot = self.builder.snapshot();
        snapshot.capture(level, x >> 4, y >> 4, z >> 4, biomes, self.settings.fancy);
        let start = Instant::now();
        let block_entities = find_block_entities(level, &snapshot, x, y, z);
        self.spent[4] += start.elapsed().as_nanos() as u64;
        self.times[4] += 1;
        (snapshot, block_entities)
    }

    /// Copies the world round a section and queues it for the builders.
    fn submit(&mut self, level: &Level, i: usize) {
        let (snapshot, block_entities) = self.capture(level, i);
        let s = &mut self.sections[i];
        s.dirty = false;
        s.urgent = false;
        s.building = s.version;
        self.builder.submit(Task {
            section: i,
            x: s.x,
            y: s.y,
            z: s.z,
            version: s.version,
            generation: self.generation,
            epoch: self.epoch,
            settings: self.settings,
            icons: self.icons.clone(),
            snapshot: Some(snapshot),
            block_entities,
            mesh: None,
            failure: None,
        });
    }

    /// Builds a section now, on this thread, and puts it on the card.
    fn build_now(&mut self, level: &Level, i: usize) {
        let (snapshot, block_entities) = self.capture(level, i);
        let version = self.sections[i].version;
        self.sections[i].dirty = false;
        self.sections[i].urgent = false;
        let mut mesh = self.builder.mesh();
        let start = Instant::now();
        self.mesher.build(&snapshot, &self.icons, self.settings, self.generation, &mut mesh);
        self.builder.recycle(snapshot);
        self.slicer.slice(&mut mesh);
        mesh.build_nanos = start.elapsed().as_nanos() as u64;
        if let Some(counter) = &self.counter {
            counter.built(mesh.build_nanos);
        }
        self.apply(i, &mesh, block_entities, version);
        self.builder.recycle_mesh(mesh);
    }

    /// Puts a section's new meshes on the card in place of its old ones.
    fn apply(&mut self, i: usize, mesh: &SectionMesh, block_entities: Vec<[i32; 3]>, version: i32) {
        self.free_geometry(i);
        let buffer = self.buffer.as_mut().expect("a buffer with a grid");
        let s = &mut self.sections[i];
        for l in 0..LAYERS {
            s.rendered[l] = mesh.rendered[l];
            if mesh.rendered[l] && !mesh.layers[l].is_empty() {
                s.start[l] = Some(buffer.upload(l, &mesh.layers[l]));
                s.count[l] = mesh.layers[l].len() as u32;
            }
        }
        s.slots = if s.start[0].is_some() { mesh.slots } else { None };
        s.bounds = mesh.bounds;
        s.visibility = mesh.visibility;
        if !s.built {
            // Built at this place for the first time: it fades in, unless it lies round the camera. Built again later
            // (a block changed), it shows the change at once, and goes on with its fade if it is still fading.
            if self.fade_nanos > 0 && s.distance > FADE_NEAR {
                s.fade_start = Some(self.fade_clock);
                if s.in_range {
                    self.fading_sections += 1;
                }
            } else {
                s.fade_start = None;
            }
        }
        s.built = true;
        s.sky_lit = mesh.touched_sky;
        s.applied = version;
        s.block_entities = block_entities;
        self.updates += 1;
    }

    fn free_geometry(&mut self, i: usize) {
        let s = &mut self.sections[i];
        s.slots = None;
        for l in 0..LAYERS {
            if let Some(handle) = s.start[l].take() {
                if let Some(buffer) = self.buffer.as_mut() {
                    buffer.free(handle, s.count[l]);
                }
                s.count[l] = 0;
            }
        }
    }

    // ------------------------------------------------------------------------------------------------ for the test harness

    /// How many sections are waiting to be built or being built; with `visible_only`, only those in view.
    pub fn count_dirty(&self, visible_only: bool) -> usize {
        self.sections.iter().filter(|s| s.in_range && s.is_pending() && (!visible_only || s.visible)).count()
    }

    /// Builds what waits, nearest first, on this thread until the deadline passes, after putting on the card what the
    /// builders finished; with `visible_only`, only what is in view. Returns how many it built.
    pub fn rebuild_dirty(&mut self, level: &Level, camera: [f64; 3], deadline: Instant, visible_only: bool) -> usize {
        if self.sections.is_empty() || !self.has_level {
            return 0;
        }
        self.follow(camera[0], camera[1], camera[2]);
        self.collect(usize::MAX);
        let mut built = 0;
        for k in 0..self.sorted.len() {
            if built > 0 && Instant::now() > deadline {
                break;
            }
            let i = self.sorted[k];
            let s = &self.sections[i];
            if s.dirty && s.in_range && (!visible_only || s.visible) {
                self.build_now(level, i);
                built += 1;
            }
        }
        built
    }

    /// Puts on the card everything the builders have finished: for tests and examples that wait for them.
    pub fn collect_all(&mut self) {
        self.collect(usize::MAX);
    }

    /// How many builds are queued or running.
    pub fn in_flight(&self) -> usize {
        self.builder.in_flight()
    }

    // ------------------------------------------------------------------------------------------------ culling

    /// Works out which sections are in view, every frame, for the camera at cam (the frustum's own place): those in the
    /// frustum that a line of sight from the eye can reach.
    ///
    /// Lines of sight pass through what does not block the view, and so from one section to the next only through
    /// faces that connect within each (`section_visibility`); and a straight one only ever goes on away from the eye's
    /// section along each axis. So the search starts at the eye's section, open every way, and goes out layer by layer,
    /// from each section only away from the eye, only by the faces that connect to those lines of sight came in by,
    /// and only into sections in the frustum. A section not built since it changed is taken to connect everything.
    /// Every section waiting to be built that is reached counts as in view. Off, or when the eye cannot be found, it
    /// goes by the frustum alone, as the game did.
    pub fn cull(&mut self, state: &DrawState, culler: &dyn Culler, cam: [f64; 3]) {
        if self.sections.is_empty() {
            return;
        }
        let eye = if self.occlusion_culling { find_eye_offset(state.get_model_view()) } else { None };
        let Some(eye) = eye else {
            self.cull_by_frustum(culler);
            return;
        };
        let ox = mth::floor_f64(cam[0] + eye[0] as f64) >> 4;
        let oy = mth::floor_f64(cam[1] + eye[1] as f64) >> 4;
        let oz = mth::floor_f64(cam[2] + eye[2] as f64) >> 4;
        self.searches += 1;
        let search = self.searches;
        for s in &mut self.sections {
            s.visible = false;
        }
        self.layer.clear();
        let mut origin = None;
        if oy >= 0 && oy < self.y_sections {
            let Some(o) = self.section_at(ox, oy, oz) else {
                self.cull_by_frustum(culler);
                return;
            };
            origin = Some(o);
            let s = &mut self.sections[o];
            s.searched = search;
            s.in_frustum = true;
            s.entries = ALL_FACES;
            self.layer.push(o);
        } else {
            // From above the world or below it, lines of sight come in through the top or the bottom of it.
            let sy = if oy >= self.y_sections { self.y_sections - 1 } else { 0 };
            let face = if oy >= self.y_sections { 1 } else { 0 };
            for (i, s) in self.sections.iter_mut().enumerate() {
                if s.in_range && s.y >> 4 == sy && culler.is_visible(&s.bb) {
                    s.searched = search;
                    s.in_frustum = true;
                    s.entries = 1 << face;
                    self.layer.push(i);
                }
            }
        }
        let mut reached = 0;
        while !self.layer.is_empty() {
            self.next_layer.clear();
            for k in 0..self.layer.len() {
                let i = self.layer[k];
                let s = &mut self.sections[i];
                s.visible = true;
                reached += 1;
                let (sx, sy, sz) = (s.x >> 4, s.y >> 4, s.z >> 4);
                let mut exits = if Some(i) == origin {
                    ALL_FACES
                } else {
                    let visibility = if s.built && !s.is_pending() { s.visibility } else { section_visibility::ALL };
                    section_visibility::exits(visibility, s.entries)
                };
                // Only away from the eye's section.
                if sy > oy {
                    exits &= !(1 << 0);
                } else if sy < oy {
                    exits &= !(1 << 1);
                }
                if sz > oz {
                    exits &= !(1 << 2);
                } else if sz < oz {
                    exits &= !(1 << 3);
                }
                if sx > ox {
                    exits &= !(1 << 4);
                } else if sx < ox {
                    exits &= !(1 << 5);
                }
                for face in 0..section_visibility::FACES as usize {
                    if (exits >> face & 1) == 0 {
                        continue;
                    }
                    let Some(n) = self.section_at(sx + FACE_X[face], sy + FACE_Y[face], sz + FACE_Z[face]) else {
                        continue;
                    };
                    let n = &mut self.sections[n];
                    if n.searched != search {
                        n.searched = search;
                        n.entries = 0;
                        n.in_frustum = culler.is_visible(&n.bb);
                        if n.in_frustum {
                            self.next_layer.push(n.index);
                        }
                    }
                    n.entries |= 1 << (face ^ 1);
                }
            }
            std::mem::swap(&mut self.layer, &mut self.next_layer);
        }
        self.reached_sections = reached;
    }

    /// The section of the view at section x, y, z, if the grid holds one there in the view.
    fn section_at(&self, x: i32, y: i32, z: i32) -> Option<usize> {
        if y < 0 || y >= self.y_sections {
            return None;
        }
        let g = self.grid_sections;
        let i = ((z.rem_euclid(g) * self.y_sections + y) * g + x.rem_euclid(g)) as usize;
        let s = &self.sections[i];
        (s.in_range && s.is_at(x << 4, y << 4, z << 4)).then_some(i)
    }

    /// As the game culled: every section with something to draw, or waiting to be built, in the frustum.
    fn cull_by_frustum(&mut self, culler: &dyn Culler) {
        let mut reached = 0;
        for s in &mut self.sections {
            if s.in_range && (!s.is_empty() || s.is_pending()) {
                s.visible = culler.is_visible(&s.bb);
            } else if !s.in_range {
                s.visible = false;
            }
            if s.visible {
                reached += 1;
            }
        }
        self.reached_sections = reached;
    }

    // ------------------------------------------------------------------------------------------------ drawing

    /// Starts a frame's drawing: the frame before was submitted.
    pub fn begin_frame(&mut self) {
        if let Some(buffer) = &mut self.buffer {
            buffer.begin_frame();
        }
    }

    /// Draws a layer (0 solid, 1 water and ice) of every section in view, nearest first, for the camera at x, y, z,
    /// with the render system's current state. Returns how many sections it drew. The solid layer of a section fading
    /// in is left for [`TerrainRenderer::render_fading`]; water fading in is drawn as much fainter.
    pub fn render(&mut self, rs: &mut RenderSystem, layer: usize, x: f64, y: f64, z: f64) -> usize {
        if self.sections.is_empty() || self.buffer.is_none() {
            return 0;
        }
        if layer == 0 {
            self.total_sections = 0;
            self.rendered_sections = 0;
            self.offscreen_sections = 0;
            self.empty_sections = 0;
            self.fading.clear();
        }
        let o = Offsets::new(x, y, z);
        // The solid layer leaves out the groups of faces turned away from the eye all through their section.
        let faces = layer == 0 && self.face_culling && self.find_eye(rs);
        if layer == 0 {
            self.fading_at = [x, y, z];
            self.fading_faces = faces;
        }
        let mut drawn = 0;
        self.buffer.as_mut().expect("a buffer").begin_draws();
        for k in 0..self.sorted.len() {
            let i = self.sorted[k];
            let s = &self.sections[i];
            if !s.in_range {
                continue;
            }
            if layer == 0 {
                self.total_sections += 1;
                if !s.rendered[0] {
                    self.empty_sections += 1;
                } else if !s.visible {
                    self.offscreen_sections += 1;
                } else {
                    self.rendered_sections += 1;
                }
            }
            if s.visible && s.rendered[layer] && s.start[layer].is_some() {
                let fade = self.fade_of(s);
                if layer == 0 && fade < 1.0 {
                    self.fading.push(i);
                } else {
                    self.add_section(i, layer, &o, faces, fade);
                }
                drawn += 1;
            }
        }
        // Water is blended over what is behind it, so its order shows: kept exactly. Solid blocks go page by page.
        let buffer = self.buffer.as_mut().expect("a buffer");
        buffer.send_draws(layer != 0);
        buffer.draw(rs);
        self.last_drawn_layer = layer as i32;
        drawn
    }

    /// Draws the solid layer of the sections in view that are fading in, which the last solid pass left out, as far
    /// faded in as each has got: over a copy of the picture as it was before them, which they are mixed with
    /// (core.wgsl). Returns how many sections it drew.
    pub fn render_fading(&mut self, rs: &mut RenderSystem) -> usize {
        let n = self.fading.len();
        if n == 0 || self.buffer.is_none() {
            return 0;
        }
        let [x, y, z] = self.fading_at;
        let o = Offsets::new(x, y, z);
        self.buffer.as_mut().expect("a buffer").begin_draws();
        for k in 0..n {
            let i = self.fading[k];
            if self.sections[i].start[0].is_some() {
                let fade = self.fade_of(&self.sections[i]);
                self.add_section(i, 0, &o, self.fading_faces, fade);
            }
        }
        let buffer = self.buffer.as_mut().expect("a buffer");
        buffer.send_draws(false);
        buffer.draw(rs);
        self.last_drawn_layer = -1;
        n
    }

    /// Adds the draws of a section's layer, as far faded in as `fade` says; the solid layer by its groups of faces.
    fn add_section(&mut self, i: usize, layer: usize, o: &Offsets, faces: bool, fade: f32) {
        let s = &self.sections[i];
        let (ox, oy, oz) = (o.x(s.x), o.y(s.y), o.z(s.z));
        let buffer = self.buffer.as_mut().expect("a buffer");
        match (layer, &s.slots) {
            (0, Some(_)) => {
                let groups = if faces {
                    facing_groups(&s.bounds, self.eye[0] - ox, self.eye[1] - oy, self.eye[2] - oz)
                } else {
                    quad_slicer::ALL
                };
                add_groups(buffer, s, groups, ox, oy, oz, fade);
            }
            _ => buffer.add_draw(s.start[layer].expect("a layer on the card"), s.count[layer], ox, oy, oz, fade),
        }
    }

    /// Draws the sections the last [`TerrainRenderer::render`] drew again: fancy water is drawn twice, its depth first.
    pub fn render_same_as_last(&mut self, rs: &mut RenderSystem, layer: usize) {
        if let Some(buffer) = &self.buffer
            && self.last_drawn_layer == layer as i32
        {
            buffer.draw(rs);
        }
    }

    /// Draws the solid layer of every section in the shadow-casting box (culled by the sun's culler, wherever the
    /// camera looks), into the shadow map, for the camera at x, y, z, with the render system's current state and
    /// matrices (the map's). Returns how many sections it drew.
    pub fn render_shadow(&mut self, rs: &mut RenderSystem, culler: &dyn Culler, x: f64, y: f64, z: f64) -> usize {
        if self.sections.is_empty() || self.buffer.is_none() {
            return 0;
        }
        let o = Offsets::new(x, y, z);
        let view = *rs.get_model_view();
        // Row 2 of the model-view: toward the light.
        self.shadow_light = [view.col(0).z, view.col(1).z, view.col(2).z];
        let [lx, ly, lz] = self.shadow_light;
        let (groups, cut_groups) = if self.shadow_culling {
            (
                shadow_groups(lx, ly, lz, self.shadow_edge_on, false),
                shadow_groups(lx, ly, lz, self.shadow_edge_on, true),
            )
        } else {
            (quad_slicer::ALL, quad_slicer::ALL)
        };
        let mut clip = *rs.get_projection();
        matrix::multiply(&mut clip, &view);
        self.shadow_sections_cut = 0;
        let mut drawn = 0;
        self.buffer.as_mut().expect("a buffer").begin_draws();
        for i in 0..self.sections.len() {
            let s = &self.sections[i];
            let Some(start) = s.start[0] else { continue };
            if !(s.in_range && s.rendered[0] && culler.is_visible(&s.bb)) {
                continue;
            }
            let fade = self.fade_of(s);
            let (ox, oy, oz) = (o.x(s.x), o.y(s.y), o.z(s.z));
            if s.slots.is_some() {
                let cut = groups != cut_groups && self.open_to_light(s, &clip, ox, oy, oz);
                if cut {
                    self.shadow_sections_cut += 1;
                }
                let buffer = self.buffer.as_mut().expect("a buffer");
                add_groups(buffer, &self.sections[i], if cut { cut_groups } else { groups }, ox, oy, oz, fade);
            } else {
                let count = s.count[0];
                self.buffer.as_mut().expect("a buffer").add_draw(start, count, ox, oy, oz, fade);
            }
            drawn += 1;
        }
        self.shadow_sections = drawn;
        let buffer = self.buffer.as_mut().expect("a buffer");
        buffer.send_draws(false);
        buffer.draw(rs);
        self.last_drawn_layer = -1;
        drawn
    }

    /// Whether light may reach a section through what the shadow pass does not draw: whether the box its faces lie in,
    /// moved toward the light until it is above the world, leaves the view or crosses the map's near plane. `m` is the
    /// map's projection times its model-view; ox, oy, oz the section's corner from the camera.
    fn open_to_light(&self, s: &TerrainSection, m: &Mat4, ox: f32, oy: f32, oz: f32) -> bool {
        let ly = self.shadow_light[1];
        let lz = self.shadow_light[2];
        if !(ly > 0.0) {
            return true;
        }
        let t = (128.0 - (s.y as f32 - REACH_BEYOND)) / ly;
        let dz = t * lz;
        let z0 = s.z as f32 - REACH_BEYOND;
        let z1 = s.z as f32 + 16.0 + REACH_BEYOND;
        if z1 + dz.max(0.0) > ((self.view_z + self.view_sections) * 16) as f32
            || z0 + dz.min(0.0) < (self.view_z * 16) as f32
        {
            return true;
        }
        let dy = t * ly;
        let row = |r: usize| [m.col(0)[r], m.col(1)[r], m.col(2)[r], m.col(3)[r]];
        let (r2, r3) = (row(2), row(3));
        for i in 0..16 {
            let x = ox + if (i & 1) == 0 { -REACH_BEYOND } else { 16.0 + REACH_BEYOND };
            let y = oy
                + if (i & 2) == 0 { -REACH_BEYOND } else { 16.0 + REACH_BEYOND }
                + if (i & 8) == 0 { 0.0 } else { dy };
            let z = oz
                + if (i & 4) == 0 { -REACH_BEYOND } else { 16.0 + REACH_BEYOND }
                + if (i & 8) == 0 { 0.0 } else { dz };
            let cz = r2[0] * x + r2[1] * y + r2[2] * z + r2[3];
            let cw = r3[0] * x + r3[1] * y + r3[2] * z + r3[3];
            if cz < -cw {
                return true;
            }
        }
        false
    }

    /// Finds where the eye is, relative to the camera's place the sections' offsets are reckoned from; false unless
    /// faces turned away are dropped, and the camera is one whose faces turned toward it are the counter-clockwise
    /// ones: a plain perspective (any zoom or shift of the picture), neither it nor the model-view mirrored.
    fn find_eye(&mut self, rs: &RenderSystem) -> bool {
        let p = rs.get_projection();
        let at = |m: &Mat4, r: usize, c: usize| m.col(c)[r];
        if !rs.is_cull_enabled()
            || at(p, 3, 0) != 0.0
            || at(p, 3, 1) != 0.0
            || at(p, 3, 2) != -1.0
            || at(p, 3, 3) != 0.0
            || at(p, 0, 3) != 0.0
            || at(p, 1, 3) != 0.0
            || at(p, 0, 0) * at(p, 1, 1) - at(p, 0, 1) * at(p, 1, 0) <= 0.0
        {
            return false;
        }
        let mut m = *rs.get_model_view();
        let det = at(&m, 0, 0) * (at(&m, 1, 1) * at(&m, 2, 2) - at(&m, 1, 2) * at(&m, 2, 1))
            - at(&m, 0, 1) * (at(&m, 1, 0) * at(&m, 2, 2) - at(&m, 1, 2) * at(&m, 2, 0))
            + at(&m, 0, 2) * (at(&m, 1, 0) * at(&m, 2, 1) - at(&m, 1, 1) * at(&m, 2, 0));
        if !(det > 0.0) || !matrix::invert(&mut m) {
            return false;
        }
        let out = matrix::transform(&m, 0.0, 0.0, 0.0, 1.0);
        if out[3] == 0.0 {
            return false;
        }
        self.eye = [out[0] / out[3], out[1] / out[3], out[2] / out[3], out[3]];
        true
    }

    // ------------------------------------------------------------------------------------------------ fading in

    /// Moves the fade clock on to now, once a frame before anything of it is drawn, unless held; fades take the
    /// seconds given (the Chunk Fade option, 0 for none). Fades that have finished end.
    pub fn advance_fades(&mut self, seconds: f32) {
        let now = Instant::now();
        if !self.fade_held
            && let Some(read) = self.fade_clock_read
        {
            self.fade_clock += (now - read).as_nanos() as i64;
        }
        self.fade_clock_read = Some(now);
        self.fade_nanos = (seconds.max(0.0) as f64 * 1.0E9) as i64;
        let mut count = 0;
        for s in &mut self.sections {
            if let Some(start) = s.fade_start {
                if self.fade_clock - start >= self.fade_nanos {
                    s.fade_start = None;
                } else if s.in_range {
                    count += 1;
                }
            }
        }
        self.fading_sections = count;
    }

    /// How far a section has faded in, 0 to 1: eased in and out over the fade's time.
    fn fade_of(&self, s: &TerrainSection) -> f32 {
        let Some(start) = s.fade_start else { return 1.0 };
        if self.fade_nanos <= 0 {
            return 1.0;
        }
        let t = (self.fade_clock - start) as f32 / self.fade_nanos as f32;
        if t >= 1.0 {
            return 1.0;
        }
        if t <= 0.0 {
            return 0.0;
        }
        t * t * (3.0 - 2.0 * t)
    }

    /// How far what stands at x, y, z (an entity, a block entity) has faded in: as far as the section it is in; not at
    /// all before that section is first built; all the way where the view holds no section for it.
    pub fn fade_at(&self, x: f64, y: f64, z: f64) -> f32 {
        if self.sections.is_empty() {
            return 1.0;
        }
        let sy = (mth::floor_f64(y) >> 4).clamp(0, self.y_sections - 1);
        match self.section_at(mth::floor_f64(x) >> 4, sy, mth::floor_f64(z) >> 4) {
            None => 1.0,
            Some(i) if self.sections[i].built => self.fade_of(&self.sections[i]),
            Some(_) => 0.0,
        }
    }

    /// Whether anything is fading in this frame: then what is drawn before the fading sections is to be kept for them
    /// to fade in over before [`TerrainRenderer::render_fading`].
    pub fn is_fading(&self) -> bool {
        self.fading_sections > 0 || !self.fading.is_empty()
    }

    /// Finishes every fade at once, unless the clock is held: for pictures of the view as it settles.
    pub fn settle_fades(&mut self) {
        if self.fade_held {
            return;
        }
        for s in &mut self.sections {
            s.fade_start = None;
        }
        self.fading_sections = 0;
    }

    /// Holds the fade clock still, every fade where it is, or lets it run on.
    pub fn hold_fades(&mut self, hold: bool) {
        self.fade_held = hold;
    }

    pub fn fades_held(&self) -> bool {
        self.fade_held
    }

    /// For the test harness (`describeFades`): the sections in the view fading in, with how far the least and the most
    /// faded in have got, and the fade's time.
    pub fn describe_fades(&self) -> String {
        let (mut count, mut least, mut most) = (0, 1.0f32, 0.0f32);
        for s in &self.sections {
            if s.in_range && s.fade_start.is_some() {
                let f = self.fade_of(s);
                if f < 1.0 {
                    count += 1;
                    least = least.min(f);
                    most = most.max(f);
                }
            }
        }
        let seconds = format!("{:.2}", self.fade_nanos as f64 / 1.0E9);
        let held = if self.fade_held { ", held" } else { "" };
        if count == 0 {
            format!("fading 0, fade {seconds} s{held}")
        } else {
            format!("fading {count} ({least:.3} to {most:.3} in), fade {seconds} s{held}")
        }
    }

    /// Every section built in the view starts fading in again, as far on as `progress` (0 to 1 of the fade's time)
    /// says; or only the one holding block x, y, z, when `only`. Returns how many; none when fades take no time.
    pub fn restart_fades(&mut self, progress: f32, only: bool, x: i32, y: i32, z: i32) -> usize {
        if self.sections.is_empty() || self.fade_nanos <= 0 {
            return 0;
        }
        let start = self.fade_clock - (progress.clamp(0.0, 1.0) as f64 * self.fade_nanos as f64) as i64;
        let mut count = 0;
        for s in &mut self.sections {
            let holds = !only || s.is_at(x & !15, y & !15, z & !15);
            if s.in_range && s.built && holds {
                s.fade_start = Some(start);
                count += 1;
            }
        }
        self.fading_sections += count;
        count
    }

    // ------------------------------------------------------------------------------------------------ what it holds

    /// Where the blocks with block entities are in the sections of the view, as their last builds found them.
    pub fn block_entities(&self) -> impl Iterator<Item = [i32; 3]> + '_ {
        self.sections.iter().filter(|s| s.in_range).flat_map(|s| s.block_entities.iter().copied())
    }

    /// Sections built since the last call, for the frames-per-second line (Java's `TerrainRenderer.updates`).
    pub fn take_updates(&mut self) -> u32 {
        std::mem::take(&mut self.updates)
    }

    /// The terrain's buffer on the card, once a grid was made.
    pub fn buffer(&self) -> Option<&TerrainBuffer> {
        self.buffer.as_ref()
    }

    pub fn buffer_mut(&mut self) -> Option<&mut TerrainBuffer> {
        self.buffer.as_mut()
    }

    /// Sections the last occlusion search reached.
    pub fn reached_sections(&self) -> usize {
        self.reached_sections
    }

    /// Toward the light, as the last shadow pass took it from its model-view.
    pub fn last_shadow_light(&self) -> [f32; 3] {
        self.shadow_light
    }

    /// Sections that crossed the shadow map's near plane in the last shadow pass.
    pub fn shadow_sections_cut(&self) -> usize {
        self.shadow_sections_cut
    }

    /// Where the game thread's share of building went since the last call, per frame over the frames given. Starts
    /// counting afresh.
    pub fn take_build_times(&mut self, frames: u32) -> String {
        let mut text = String::from("game thread ms/frame:");
        for i in 0..SPENT.len() {
            text.push_str(&format!(
                " {} {:.3} ({})",
                SPENT[i],
                self.spent[i] as f64 / 1.0E6 / frames.max(1) as f64,
                self.times[i]
            ));
            self.spent[i] = 0;
            self.times[i] = 0;
        }
        text
    }

    /// "C: drawn/total. F: out of view, E: empty", as the game always showed it.
    pub fn gather_stats(&self) -> String {
        format!(
            "C: {}/{}. F: {}, E: {}",
            self.rendered_sections, self.total_sections, self.offscreen_sections, self.empty_sections
        )
    }

    /// What the terrain costs: builds in flight, the buffer, shadow sections, failures.
    pub fn gather_build_stats(&self) -> String {
        let Some(buffer) = &self.buffer else { return "T: none".into() };
        format!(
            "T: {} building, {} MB in {} pages ({} MB used, {} ranges, {} free), {} draws in {} calls, shadow {}, failed {}",
            self.builder.in_flight(),
            buffer.page_bytes() >> 20,
            buffer.pages(),
            (buffer.used_vertices() * crate::gpu::vertex_layout::STRIDE) >> 20,
            buffer.ranges(),
            buffer.free_ranges(),
            buffer.draws(),
            buffer.batches(),
            self.shadow_sections,
            self.failures
        )
    }
}

/// Whether the chunks a copy of the world round a section reads (its own and the eight round it) are all there.
fn chunks_loaded(level: &Level, s: &TerrainSection) -> bool {
    let (cx, cz) = (s.x >> 4, s.z >> 4);
    (cx - 1..=cx + 1).all(|x| (cz - 1..=cz + 1).all(|z| level.has_chunk(x, z)))
}

/// The blocks of a section with block entities, looked for in the copy just taken, which holds the same.
fn find_block_entities(level: &Level, snapshot: &SectionSnapshot, x0: i32, y0: i32, z0: i32) -> Vec<[i32; 3]> {
    let entity_tiles = &blocks().is_entity_tile;
    let mut found = Vec::new();
    for y in y0..y0 + 16 {
        for z in z0..z0 + 16 {
            for x in x0..x0 + 16 {
                let id = snapshot.get_tile(x, y, z);
                // Only block entities with a renderer are kept (`hasRenderer`). Java's asking also made the entity of a
                // block that should have one; the renderer only reads the level, so such a block draws none.
                if id > 0
                    && entity_tiles[id as usize]
                    && level.get_tile_entity(x, y, z).is_some_and(|e| crate::block_entity::view_of(e).is_some())
                {
                    found.push([x, y, z]);
                }
            }
        }
    }
    found
}

/// Where the eye is from the camera's place, by the model-view: the inverse's image of the origin.
fn find_eye_offset(model_view: &Mat4) -> Option<[f32; 3]> {
    let mut m = *model_view;
    if !matrix::invert(&mut m) {
        return None;
    }
    let out = matrix::transform(&m, 0.0, 0.0, 0.0, 1.0);
    if out[3] == 0.0 {
        return None;
    }
    Some([out[0] / out[3], out[1] / out[3], out[2] / out[3]])
}

/// Adds a draw of each run of a section's solid groups that are among those given (bits by the slicer's groups),
/// empty groups joining the runs either side, faded in as far as `fade` says.
fn add_groups(buffer: &mut TerrainBuffer, s: &TerrainSection, groups: u32, ox: f32, oy: f32, oz: f32, fade: f32) {
    let slots = s.slots.as_ref().expect("a sorted section");
    let start = s.start[0].expect("a solid layer on the card");
    let mut from: Option<usize> = None;
    for g in 0..=quad_slicer::SLOTS {
        let inside = g < quad_slicer::SLOTS && ((groups >> g & 1) != 0 || slots[g] == slots[g + 1]);
        if inside {
            if from.is_none() {
                from = Some(g);
            }
        } else if let Some(f) = from.take() {
            let first = slots[f];
            let quads = slots[g] - first;
            if quads > 0 {
                buffer.add_draw(start + first as u64 * 4, quads * 4, ox, oy, oz, fade);
            }
        }
    }
}

/// The groups that can show to an eye at ex, ey, ez relative to a section's corner, whose groups' nearest planes are
/// the bounds given: each way's unless the eye is behind the plane of the nearest face going that way, and those that
/// face no one way.
pub fn facing_groups(bounds: &[f32; 6], ex: f32, ey: f32, ez: f32) -> u32 {
    let mut groups = 1 << quad_slicer::NO_SHADOW | 1 << quad_slicer::UNALIGNED;
    let e = [ex, ey, ez];
    for f in 0..6 {
        let along = e[f >> 1];
        let seen = if (f & 1) == 0 { along > bounds[f] - BEHIND } else { along < bounds[f] + BEHIND };
        if seen {
            groups |= 1 << quad_slicer::SOLID_SLOT[f] | 1 << quad_slicer::OTHER_SLOT[f];
        }
    }
    groups
}

/// The groups that can show in the shadow map of a light lying the way lx, ly, lz (toward it): each way's facing the
/// light; of those facing away, all but solid blocks' faces (all, with `solid_back`); those edge on to it only if
/// asked; and what faces no one way. What casts no shadow is left out.
pub fn shadow_groups(lx: f32, ly: f32, lz: f32, edge_on: bool, solid_back: bool) -> u32 {
    let mut groups = 1 << quad_slicer::UNALIGNED;
    let l = [lx, ly, lz];
    for f in 0..6 {
        let toward = if (f & 1) == 0 { l[f >> 1] } else { -l[f >> 1] };
        if toward > 0.0 || toward == 0.0 && edge_on || toward < 0.0 && solid_back {
            groups |= 1 << quad_slicer::SOLID_SLOT[f] | 1 << quad_slicer::OTHER_SLOT[f];
        } else if toward < 0.0 {
            groups |= 1 << quad_slicer::OTHER_SLOT[f];
        }
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `place` puts the view's sections from `(x - 8 - v * 8 + 15) / 16` on; for every camera place, they reach
    /// exactly as far as [`view_radius_chunks`] says from the camera's chunk.
    #[test]
    fn the_view_reaches_its_radius() {
        for distance in 0..4 {
            let v = view_sections(distance);
            let r = view_radius_chunks(distance);
            let mut reach = 0;
            for x in -64i32..64 {
                let c = x.div_euclid(16);
                let first = (x - 8 - v * 8 + 15).div_euclid(16);
                reach = reach.max(c - first).max(first + v - 1 - c);
            }
            assert_eq!(reach, r, "render distance {distance}");
        }
        assert_eq!([0, 1, 2, 3].map(view_radius_chunks), [13, 9, 5, 3]);
    }

    #[test]
    fn offsets_are_exact_and_shared_edges_agree() {
        let o = Offsets::new(1234567.3, 70.9, -98765.123);
        // A vertex 16 blocks into a section is where the next section starts.
        assert_eq!(o.x(1234560) + 16.0, o.x(1234576));
        assert_eq!(o.z(-98768) + 16.0, o.z(-98752));
        assert!((o.y(64) - (64.0 - 70.9)).abs() < 1.0 / 2048.0);
    }

    #[test]
    fn groups_behind_the_eye_are_left_out() {
        // A section whose +y faces are all at y = 15 and -y faces at y = 0: from above, only +y shows.
        let bounds = [0.0, 16.0, 15.0, 0.0, 0.0, 16.0];
        let g = facing_groups(&bounds, 8.0, 40.0, 8.0);
        assert_ne!(g & 1 << quad_slicer::SOLID_POS_Y, 0);
        assert_eq!(g & 1 << quad_slicer::SOLID_NEG_Y, 0);
        assert_ne!(g & 1 << quad_slicer::UNALIGNED, 0);
        // The sun overhead: up faces cast, solid down faces do not, edges on as asked.
        let s = shadow_groups(0.0, 1.0, 0.0, true, false);
        assert_ne!(s & 1 << quad_slicer::SOLID_POS_Y, 0);
        assert_eq!(s & 1 << quad_slicer::SOLID_NEG_Y, 0);
        assert_ne!(s & 1 << quad_slicer::OTHER_NEG_Y, 0);
        assert_eq!(s & 1 << quad_slicer::NO_SHADOW, 0);
    }
}
