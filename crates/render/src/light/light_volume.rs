//! The light round the camera, in a grid of cells a block each, for the shaders to read at every corner they light,
//! blended over the cells round it the way smooth lighting blends the light of the blocks round a corner (see
//! core.wgsl) (Java: `client.renderer.LightVolume`):
//! - **The world's light:** each block's sky light and block light as the game's own light engine has it, whether the
//!   block is open (not one that stops light), and whether it hides the corners round it and walls off a corner's
//!   place, as the block renderer lights corners. Entities, particles and the rain are lit by it at each of their
//!   corners, so that their light changes smoothly as they move instead of a block at a time.
//! - **The moving lights:** a torch, glowstone or a jack-o'-lantern held or dropped, anything on fire, a ghast's
//!   fireball, lightning, a lit TNT block ([`LightSources`]). Each spreads as block light spreads, a level less a block,
//!   through open cells only, so walls stop it. It is worked out again in a frame in which one of them moved or the
//!   blocks round them changed, and it lights everything, the world's blocks too.
//! - **The falling blocks:** how much of each cell they fill, and how much less sky light and block light they leave
//!   the cells round them, as the blocks they were and will be do ([`FallingLight`]). The world's blocks round one are
//!   shaded by it as by a block there, so nothing changes as it goes over from block to falling and back.
//!
//! The grid is [`SIZE`] blocks across and the world's [`HEIGHT`] high, and wraps round in x and z (the block at x is in
//! cell x mod SIZE), so as the camera moves on only the chunks coming into it are read, and a section of a chunk is read
//! again when its blocks or their light change ([`LightVolume::blocks_changed`]). The shaders leave closed cells out of
//! their blends, so that a wall neither darkens the floor beside it nor lets light through to its other side, and they
//! leave out the cells of chunks not yet read, falling back on the light a thing was drawn with.
//!
//! **How light changes reach it.** A section is read again whenever the level renderer hears that blocks in it
//! changed: `tile_changed` and `set_tiles_dirty` call [`LightVolume::blocks_changed`], as the Java's did. The light
//! engine (WP08) reports each section whose light it changed once a run, through `LevelListener::section_light_changed`,
//! whose default marks the section's blocks dirty with `set_tiles_dirty`: so the section is read again once, after the
//! run, with its settled light, and its mesh is built again (the mesh carries its light too). In exact runs (WP24) the
//! renderer hears `tile_changed` for each light value set instead, which marks the same sections.
//!
//! The grid's three textures are made on the first [`LightVolume::update`] and bound through
//! `FrameInputs::set_light_volume`. What is sent to them goes through a [`VolumeSink`], so that tests can read it
//! without a graphics card.

use super::falling_light::FallingLight;
use super::light_sources::{self, LightSources};
use crate::gpu::frame_profiler::LIGHT_VOLUME;
use crate::gpu::{FrameUniforms, RenderSystem};
use crate::terrain::block_renderer::FallingCover;
use pc_core::java::{round_f32, round_f64};
use pc_core::mth;
use pc_world::block::blocks;
use pc_world::level::Level;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

/// The grid's width and depth in blocks.
pub const SIZE: i32 = 256;
/// The grid's height: the world's.
pub const HEIGHT: i32 = 128;
const CELLS: usize = (SIZE * HEIGHT * SIZE) as usize;
const CHUNKS: i32 = SIZE / 16;
const SECTIONS: i32 = HEIGHT / 16;
const BRICKS: usize = (CHUNKS * SECTIONS * CHUNKS) as usize;
/// How far from the camera the falling blocks shade what is round them: as far as core.wgsl trusts the grid.
const FALLING_REACH: f64 = 112.0;
/// The world grid's fourth byte, for core.wgsl to light a corner again as the block renderer's `lightCorners` lit
/// it: whether a block hides the corners round it from the light all round (ambient occlusion), and whether it walls
/// off a corner's place (two that do, beside the place in front of a face, stand the first for the place between
/// them).
const HIDES: u8 = 1;
const WALLS: u8 = 2;
/// How far from the camera a moving light is drawn, in blocks, and from where it fades away. The camera is always at
/// least 112 blocks inside the grid, so the light reaches no further than the grid.
const LIGHT_REACH: f32 = 88.0;
const LIGHT_FADE: f32 = 72.0;
const MAX_LIGHTS: usize = 64;
/// How long a frame may spend reading chunks into the grid; at least one chunk is always read.
const FILL_BUDGET: Duration = Duration::from_micros(1500);
/// A closed cell: the moving lights do not get into it.
const CLOSED: u8 = 15;

/// What the grid takes of each block id.
struct Tables {
    /// The block light each block id takes, as the game's light engine has it: 1 (air) to 15 (closed).
    cost: [u8; 256],
    /// [`HIDES`] and [`WALLS`] of each block id.
    flags: [u8; 256],
    /// The grid's chunks by their place from the camera's chunk, nearest first: `(dx + 8) << 8 | (dz + 8)`.
    order: [i32; (CHUNKS * CHUNKS) as usize],
}

static TABLES: LazyLock<Tables> = LazyLock::new(|| {
    let b = blocks();
    let mut cost = [0u8; 256];
    let mut flags = [0u8; 256];
    for id in 0..256 {
        let takes = if b.get(id as i32).is_none() { 0 } else { b.light_block[id] };
        cost[id] = if takes >= 15 { CLOSED } else { takes.max(1) as u8 };
        let hides = b.solid[id] && b.light_emission[id] == 0;
        flags[id] = (if hides { HIDES } else { 0 }) | (if b.translucent[id] { 0 } else { WALLS });
    }

    let mut by_distance = Vec::with_capacity((CHUNKS * CHUNKS) as usize);
    for dz in -CHUNKS / 2..CHUNKS / 2 {
        for dx in -CHUNKS / 2..CHUNKS / 2 {
            let d = ((2 * dx + 1) * (2 * dx + 1) + (2 * dz + 1) * (2 * dz + 1)) as i64;
            by_distance.push(d << 16 | ((dx + CHUNKS / 2) as i64) << 8 | (dz + CHUNKS / 2) as i64);
        }
    }
    by_distance.sort_unstable();
    let order = std::array::from_fn(|i| (by_distance[i] & 0xFFFF) as i32);
    Tables { cost, flags, order }
});

/// Where what the grid sends to the graphics card goes: each a brick of 16 cells a side, its least corner in the grid
/// (x, y, z in cells), its texels with x fastest, then y, then z. The game's is the grid's textures; a test's keeps
/// them in memory.
pub trait VolumeSink {
    /// The world's light: four bytes a cell (sky light and block light 17 a level, 255 if open, the flags).
    fn world(&mut self, x: u32, y: u32, z: u32, texels: &[u8]);
    /// The moving lights: a byte a cell, 16 a level.
    fn dynamic(&mut self, x: u32, y: u32, z: u32, texels: &[u8]);
    /// The falling blocks: four bytes a cell (less sky light, less block light, how much they fill, 0).
    fn falling(&mut self, x: u32, y: u32, z: u32, texels: &[u8]);
}

/// The grid's three textures.
struct VolumeTextures {
    world: wgpu::Texture,
    dynamic: wgpu::Texture,
    falling: wgpu::Texture,
}

impl VolumeTextures {
    fn new(device: &wgpu::Device) -> Self {
        let texture = |label, format| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: SIZE as u32, height: HEIGHT as u32, depth_or_array_layers: SIZE as u32 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D3,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        Self {
            world: texture("light volume: world", wgpu::TextureFormat::Rgba8Unorm),
            dynamic: texture("light volume: moving lights", wgpu::TextureFormat::R8Unorm),
            falling: texture("light volume: falling blocks", wgpu::TextureFormat::Rgba8Unorm),
        }
    }

    fn views(&self) -> [wgpu::TextureView; 3] {
        [&self.world, &self.dynamic, &self.falling].map(|t| t.create_view(&wgpu::TextureViewDescriptor::default()))
    }
}

/// Sends bricks to the grid's textures with the queue, counting the bytes.
struct GpuSink<'a> {
    queue: &'a wgpu::Queue,
    textures: &'a VolumeTextures,
    bytes: u64,
}

impl GpuSink<'_> {
    fn send(&mut self, texture: &wgpu::Texture, bytes_per_texel: u32, x: u32, y: u32, z: u32, texels: &[u8]) {
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z },
                aspect: wgpu::TextureAspect::All,
            },
            texels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(16 * bytes_per_texel),
                rows_per_image: Some(16),
            },
            wgpu::Extent3d { width: 16, height: 16, depth_or_array_layers: 16 },
        );
        self.bytes += texels.len() as u64;
    }
}

impl VolumeSink for GpuSink<'_> {
    fn world(&mut self, x: u32, y: u32, z: u32, texels: &[u8]) {
        let texture = &self.textures.world;
        self.send(texture, 4, x, y, z, texels);
    }

    fn dynamic(&mut self, x: u32, y: u32, z: u32, texels: &[u8]) {
        let texture = &self.textures.dynamic;
        self.send(texture, 1, x, y, z, texels);
    }

    fn falling(&mut self, x: u32, y: u32, z: u32, texels: &[u8]) {
        let texture = &self.textures.falling;
        self.send(texture, 4, x, y, z, texels);
    }
}

/// See the module documentation.
pub struct LightVolume {
    /// The block light each cell takes, 1 to 15 (closed).
    costs: Vec<u8>,
    /// The moving lights' level in each cell, times 16.
    dynamic: Vec<u8>,
    world_staging: Vec<u8>,
    dynamic_staging: Vec<u8>,

    // The light round the falling blocks where they are drawn this frame (see move_falling_blocks); the bricks of the
    // grid it changes, this frame and last, which are sent again; and the camera they are near.
    falling_light: FallingLight,
    falling_staging: Vec<u8>,
    falling_bricks: Vec<u16>,
    last_falling_bricks: Vec<u16>,
    in_falling_bricks: Vec<bool>,
    falling_order: Vec<(u16, u32)>,
    falling_cam_x: f64,
    falling_cam_z: f64,

    // The chunk in each of the grid's places, by (z & 15) * 16 + (x & 15), whether it was there to read, and which of
    // its sections are to be read (again).
    slot_x: [i32; (CHUNKS * CHUNKS) as usize],
    slot_z: [i32; (CHUNKS * CHUNKS) as usize],
    slot_read: [bool; (CHUNKS * CHUNKS) as usize],
    slot_dirty: [i32; (CHUNKS * CHUNKS) as usize],

    // The moving lights: this frame's (STRIDE floats each), last frame's rounded, the cells they lit, the buckets of
    // cells still to spread from by their light, and the bricks of 16 cells a side to send to the graphics card, by
    // (z >> 4) * 128 + (y >> 4) * 16 + (x >> 4) of their cells in the grid.
    sources: LightSources,
    lights: [f32; MAX_LIGHTS * light_sources::STRIDE],
    last_lights: [i64; MAX_LIGHTS * light_sources::STRIDE],
    last_light_count: usize,
    lights_stale: bool,
    lit: Vec<i32>,
    queue: Vec<Vec<i32>>,
    dynamic_dirty: Vec<bool>,
    /// Whether falling blocks shade the moving lights this frame.
    falling_shade: bool,

    // What the grid costs, for the debug screen: the sections read last frame, and the time this thread spends on the
    // grid a frame, in milliseconds, smoothed over frames.
    sections_read: i32,
    cpu_time: f32,
    /// Bytes sent to the graphics card in the last update.
    bytes_sent: u64,

    sky: bool,
    /// The grid's least corner in the world, in blocks: chunk-aligned, with the camera's chunk in the middle.
    window_x: i32,
    window_z: i32,
    /// How long a frame may read chunks; `None` reads every chunk that is due (tests).
    fill_budget: Option<Duration>,
    /// The textures, once made; `None` again after [`Self::set_level`], so that new ones (all zero) are made.
    textures: Option<VolumeTextures>,
}

impl Default for LightVolume {
    fn default() -> Self {
        Self::new()
    }
}

impl LightVolume {
    pub fn new() -> Self {
        LazyLock::force(&TABLES);
        let mut v = Self {
            costs: vec![CLOSED; CELLS],
            dynamic: vec![0; CELLS],
            world_staging: vec![0; 16 * 16 * 16 * 4],
            dynamic_staging: vec![0; 16 * 16 * 16],
            falling_light: FallingLight::new(),
            falling_staging: vec![0; 16 * 16 * 16 * 4],
            falling_bricks: Vec::new(),
            last_falling_bricks: Vec::new(),
            in_falling_bricks: vec![false; BRICKS],
            falling_order: Vec::new(),
            falling_cam_x: 0.0,
            falling_cam_z: 0.0,
            slot_x: [i32::MIN; (CHUNKS * CHUNKS) as usize],
            slot_z: [i32::MIN; (CHUNKS * CHUNKS) as usize],
            slot_read: [false; (CHUNKS * CHUNKS) as usize],
            slot_dirty: [0; (CHUNKS * CHUNKS) as usize],
            sources: LightSources::new(),
            lights: [0.0; MAX_LIGHTS * light_sources::STRIDE],
            last_lights: [0; MAX_LIGHTS * light_sources::STRIDE],
            last_light_count: 0,
            lights_stale: true,
            lit: Vec::with_capacity(4096),
            queue: (0..241).map(|_| Vec::new()).collect(),
            dynamic_dirty: vec![false; BRICKS],
            falling_shade: false,
            sections_read: 0,
            cpu_time: 0.0,
            bytes_sent: 0,
            sky: false,
            window_x: 0,
            window_z: 0,
            fill_budget: Some(FILL_BUDGET),
            textures: None,
        };
        v.forget();
        v
    }

    /// Starts over for another level, or none: every chunk is read again, and the textures start empty (`setLevel`).
    /// The level renderer calls it when its level changes; the Java's `update` also did when it saw another level.
    pub fn set_level(&mut self) {
        self.forget();
        self.sources.set_level();
    }

    fn forget(&mut self) {
        self.slot_x.fill(i32::MIN);
        self.slot_z.fill(i32::MIN);
        self.slot_read.fill(false);
        self.slot_dirty.fill(0);
        self.costs.fill(CLOSED);
        for &cell in &self.lit {
            self.dynamic[cell as usize] = 0;
        }
        self.lit.clear();
        self.last_light_count = 0;
        self.lights_stale = true;
        self.dynamic_dirty.fill(false);
        for &b in self.falling_bricks.iter().chain(&self.last_falling_bricks) {
            self.in_falling_bricks[b as usize] = false;
        }
        self.falling_bricks.clear();
        self.last_falling_bricks.clear();
        // Java cleared the textures (glClearTexImage); new ones start at zero.
        self.textures = None;
    }

    /// How long a frame may read chunks into the grid (1.5 ms in the game; at least one chunk is always read), or
    /// `None` to read all that are due: for tests, whose results must not hang on the clock.
    pub fn set_fill_budget(&mut self, budget: Option<Duration>) {
        self.fill_budget = budget;
    }

    /// Blocks from x0, y0, z0 to x1, y1, z1 changed, or their light did: their sections are read again
    /// (`blocksChanged`).
    pub fn blocks_changed(&mut self, x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32) {
        let s0 = (y0 >> 4).max(0);
        let s1 = (y1 >> 4).min(SECTIONS - 1);
        let cx0 = (x0 >> 4).max(self.window_x >> 4);
        let cx1 = (x1 >> 4).min((self.window_x >> 4) + CHUNKS - 1);
        let cz0 = (z0 >> 4).max(self.window_z >> 4);
        let cz1 = (z1 >> 4).min((self.window_z >> 4) + CHUNKS - 1);
        if s0 > s1 {
            return;
        }

        let sections = (2 << s1) - (1 << s0);
        for cz in cz0..=cz1 {
            for cx in cx0..=cx1 {
                let slot = ((cz & 15) << 4 | cx & 15) as usize;
                if self.slot_x[slot] == cx && self.slot_z[slot] == cz {
                    self.slot_dirty[slot] |= sections;
                }
            }
        }
    }

    /// Brings the grid up to date for the frame about to be drawn, round the camera at x, y, z (at the partial tick
    /// `a`), sends what changed to the graphics card and tells the shaders where the grid is (the frame's `volume`,
    /// sent with its next upload): the chunks that came into the grid or changed, then the falling blocks, then the
    /// moving lights (`update`).
    pub fn update(&mut self, rs: &mut RenderSystem, level: &Level, x: f64, y: f64, z: f64, a: f32) {
        let start = Instant::now();
        rs.begin_section(LIGHT_VOLUME);
        let textures = match self.textures.take() {
            Some(t) => t,
            None => {
                let t = VolumeTextures::new(&rs.device);
                rs.inputs().set_light_volume(Some(t.views()));
                t
            }
        };
        let queue = rs.queue.clone();
        let mut sink = GpuSink { queue: &queue, textures: &textures, bytes: 0 };
        let volume = self.update_with(level, x, y, z, a, &mut sink);
        let bytes = sink.bytes;
        self.textures = Some(textures);
        self.bytes_sent = bytes;
        rs.profiler.upload(bytes);
        rs.frame.set(FrameUniforms::VOLUME, volume[0], volume[1], volume[2], volume[3]);
        rs.end_section(LIGHT_VOLUME);
        self.cpu_time += (start.elapsed().as_secs_f32() * 1000.0 - self.cpu_time) * 0.05;
    }

    /// [`Self::update`]'s work, sending what changed to `sink`; returns the frame's `volume` uniform: the camera's place
    /// in the grid (x and z wrapped), and 1 for a grid that holds the world.
    pub fn update_with(
        &mut self,
        level: &Level,
        x: f64,
        y: f64,
        z: f64,
        a: f32,
        sink: &mut dyn VolumeSink,
    ) -> [f32; 4] {
        self.sky = !level.dimension.has_ceiling;
        let cx = mth::floor_f64(x) >> 4;
        let cz = mth::floor_f64(z) >> 4;
        self.window_x = (cx - CHUNKS / 2) * 16;
        self.window_z = (cz - CHUNKS / 2) * 16;
        self.sections_read = 0;
        self.fill(level, cx, cz, sink);
        self.move_falling_blocks(level, x, z, a, sink);
        self.move_lights(level, x, y, z, a, sink);
        let size = SIZE as f64;
        let px = (x - (x / size).floor() * size) as f32;
        let pz = (z - (z / size).floor() * size) as f32;
        [px, y as f32, pz, 1.0]
    }

    /// A line for the debug screen: what the grid costs (`gatherStats`).
    pub fn gather_stats(&self) -> String {
        format!(
            "L: {} lights, {} sections read, {:.2} ms cpu",
            self.last_light_count, self.sections_read, self.cpu_time
        )
    }

    /// The sections read and the bytes sent in the last update, for measurements.
    pub fn last_update(&self) -> (i32, u64) {
        (self.sections_read, self.bytes_sent)
    }

    // ------------------------------------------------------------------------------------------------ the world

    /// Reads into the grid the chunks that came into it and the sections that changed, nearest the camera first, for
    /// as long as the frame allows.
    fn fill(&mut self, level: &Level, cx: i32, cz: i32, sink: &mut dyn VolumeSink) {
        let deadline = self.fill_budget.map(|b| Instant::now() + b);
        let mut any = false;
        for &place in &TABLES.order {
            let x = cx + (place >> 8) - CHUNKS / 2;
            let z = cz + (place & 0xFF) - CHUNKS / 2;
            let slot = ((z & 15) << 4 | x & 15) as usize;
            if self.slot_x[slot] != x || self.slot_z[slot] != z {
                self.slot_x[slot] = x;
                self.slot_z[slot] = z;
                self.slot_read[slot] = false;
                self.slot_dirty[slot] = (1 << SECTIONS) - 1;
            } else if !self.slot_read[slot] && self.slot_dirty[slot] == 0 && level.has_chunk(x, z) {
                // A chunk that was not there to read has come since.
                if level.get_chunk(x, z).is_some() {
                    self.slot_dirty[slot] = (1 << SECTIONS) - 1;
                }
            }

            if self.slot_dirty[slot] != 0 && (!any || deadline.is_none_or(|d| Instant::now() < d)) {
                self.read_chunk(level, slot, x, z, sink);
                any = true;
            }
        }
    }

    fn read_chunk(&mut self, level: &Level, slot: usize, x: i32, z: i32, sink: &mut dyn VolumeSink) {
        let chunk = if level.has_chunk(x, z) { level.get_chunk(x, z) } else { None };
        let read = chunk.is_some();
        self.slot_read[slot] = read;
        let sections = self.slot_dirty[slot];
        self.slot_dirty[slot] = 0;
        let tx = (x & 15) << 4;
        let tz = (z & 15) << 4;
        let tables = &*TABLES;
        for s in 0..SECTIONS {
            if (sections >> s & 1) == 0 {
                continue;
            }

            let section = chunk.and_then(|c| c.section(s as usize));
            let out = &mut self.world_staging;
            let mut at = 0;
            for lz in 0..16 {
                for ly in 0..16 {
                    let y = s << 4 | ly;
                    let cell = ((tz | lz) << 15 | y << 8 | tx) as usize;
                    for lx in 0..16 {
                        if !read {
                            // Nothing to go by: closed to the moving lights, and left out of the shaders' blends.
                            self.costs[cell + lx] = CLOSED;
                            out[at..at + 4].fill(0);
                            at += 4;
                            continue;
                        }

                        // The section keeps its blocks by x, z, y, and its light likewise. A section the chunk does
                        // not keep is air, open to the sky, with no block light.
                        let i = (lx as i32) << 8 | lz << 4 | ly;
                        let (id, sky, block) = match section {
                            Some(s) => (
                                s.get_block_index(i as usize),
                                s.sky_light.get_index(i as usize),
                                s.block_light.get_index(i as usize),
                            ),
                            None => (0, pc_world::chunk::section::DEFAULT_SKY_LIGHT as i32, 0),
                        };
                        let id = (id & 255) as usize;
                        let cost = tables.cost[id];
                        self.costs[cell + lx] = cost;
                        if cost == CLOSED {
                            out[at..at + 4].copy_from_slice(&[0, 0, 0, tables.flags[id]]);
                        } else {
                            let sky = if self.sky { sky } else { 0 };
                            out[at..at + 4].copy_from_slice(&[
                                (sky * 17) as u8,
                                (block * 17) as u8,
                                255,
                                tables.flags[id],
                            ]);
                        }
                        at += 4;
                    }
                }
            }

            sink.world(tx as u32, (s << 4) as u32, tz as u32, &self.world_staging);
            self.sections_read += 1;
        }

        // The moving lights spread through these cells, which may have opened or closed.
        self.lights_stale = true;
    }

    // ------------------------------------------------------------------------------------------------ moving lights

    /// Spreads the moving lights into the cells round them again, if any of them moved or the blocks round them
    /// changed.
    fn move_lights(&mut self, level: &Level, x: f64, y: f64, z: f64, a: f32, sink: &mut dyn VolumeSink) {
        let count = self.sources.collect(level, a, x, y, z, LIGHT_REACH, LIGHT_FADE, MAX_LIGHTS, &mut self.lights);
        // The falling blocks shade the moving lights as blocks do: while any fall, or just landed, it is spread again.
        let mut moved =
            self.lights_stale || count != self.last_light_count || count > 0 && self.falling_light.changed();
        for i in 0..count * light_sources::STRIDE {
            // Where a light is to a 64th of a block, how bright to a 16th of a level.
            let rounded = round_f64(self.lights[i] as f64 * if (i & 3) == 3 { 16.0 } else { 64.0 });
            moved |= rounded != self.last_lights[i];
            self.last_lights[i] = rounded;
        }

        self.last_light_count = count;
        self.lights_stale = false;
        if !moved {
            return;
        }

        // Take the light away from where it was, then spread it from where the lights are now.
        for i in 0..self.lit.len() {
            let cell = self.lit[i];
            self.dynamic[cell as usize] = 0;
            self.dynamic_dirty[brick_of(cell)] = true;
        }

        self.lit.clear();
        self.falling_shade = self.falling_light.result_count() > 0;
        for i in 0..count {
            let l = &self.lights[i * 4..i * 4 + 4];
            let (lx, ly, lz, ll) = (l[0], l[1], l[2], l[3]);
            self.seed(lx, ly, lz, ll);
        }

        self.spread();
        for b in 0..BRICKS {
            if self.dynamic_dirty[b] {
                self.dynamic_dirty[b] = false;
                self.send_dynamic(b, sink);
            }
        }
    }

    /// Lights the eight cells round a light: each by the light's level less its distance from the light's place, along
    /// the blocks' rows as block light goes, so the light moves smoothly between cells rather than jumping a block at a
    /// time.
    fn seed(&mut self, x: f32, y: f32, z: f32, level: f32) {
        let x0 = mth::floor(x - 0.5);
        let y0 = mth::floor(y - 0.5);
        let z0 = mth::floor(z - 0.5);
        for dy in 0..2 {
            let cy = y0 + dy;
            if !(0..HEIGHT).contains(&cy) {
                continue;
            }

            for dz in 0..2 {
                for dx in 0..2 {
                    let cx = x0 + dx;
                    let cz = z0 + dz;
                    let distance =
                        (x - cx as f32 - 0.5).abs() + (y - cy as f32 - 0.5).abs() + (z - cz as f32 - 0.5).abs();
                    let value = round_f32((level - distance) * 16.0);
                    let cell = (cz & (SIZE - 1)) << 15 | cy << 8 | cx & (SIZE - 1);
                    if value > 0 && self.costs[cell as usize] != CLOSED {
                        self.raise(cell, value);
                    }
                }
            }
        }
    }

    /// Spreads the light outward from the brightest cells down: each open cell beside a lit one gets its light less
    /// what the cell takes, at least a level, unless it has more already. A cell is spread from once, at its brightest.
    fn spread(&mut self) {
        let cells_mask = CELLS as i32 - 1;
        for v in (17..=240).rev() {
            let mut i = 0;
            while i < self.queue[v as usize].len() {
                let cell = self.queue[v as usize][i];
                i += 1;
                if self.dynamic[cell as usize] as i32 != v {
                    continue;
                }

                let y = cell >> 8 & (HEIGHT - 1);
                self.spread_to(cell & !(SIZE - 1) | (cell + 1) & (SIZE - 1), v);
                self.spread_to(cell & !(SIZE - 1) | (cell - 1) & (SIZE - 1), v);
                if y < HEIGHT - 1 {
                    self.spread_to(cell + 256, v);
                }
                if y > 0 {
                    self.spread_to(cell - 256, v);
                }
                self.spread_to((cell + (1 << 15)) & cells_mask, v);
                self.spread_to((cell - (1 << 15)) & cells_mask, v);
            }
            self.queue[v as usize].clear();
        }

        for v in 0..=16 {
            self.queue[v].clear();
        }
    }

    fn spread_to(&mut self, cell: i32, from: i32) {
        let takes = self.costs[cell as usize];
        if takes != CLOSED {
            let mut cost = takes as i32 * 16;
            if self.falling_shade {
                // A cell the falling blocks fill takes all the light, as a block does; one they fill partly, a share.
                cost += ((256 - self.falling_light.open_share(cell)) * (240 - cost)) >> 8;
            }
            self.raise(cell, from - cost);
        }
    }

    fn raise(&mut self, cell: i32, value: i32) {
        if value <= self.dynamic[cell as usize] as i32 {
            return;
        }

        if self.dynamic[cell as usize] == 0 {
            self.lit.push(cell);
            self.dynamic_dirty[brick_of(cell)] = true;
        }

        self.dynamic[cell as usize] = value as u8;
        self.queue[value as usize].push(cell);
    }

    /// Sends a brick of the moving light to the graphics card.
    fn send_dynamic(&mut self, b: usize, sink: &mut dyn VolumeSink) {
        let (bx, by, bz) = brick_corner(b);
        let mut at = 0;
        for lz in 0..16 {
            for ly in 0..16 {
                let from = ((bz | lz) << 15 | (by | ly) << 8 | bx) as usize;
                self.dynamic_staging[at..at + 16].copy_from_slice(&self.dynamic[from..from + 16]);
                at += 16;
            }
        }
        sink.dynamic(bx as u32, by as u32, bz as u32, &self.dynamic_staging);
    }

    // ------------------------------------------------------------------------------------------------ falling blocks

    /// Works out the light round the falling blocks where they are drawn this frame, as the game's light engine would
    /// have it with them blocks there ([`FallingLight`]), for core.wgsl to light the world's blocks and everything else
    /// round them by: then nothing changes as a block goes over to falling and back, and as it falls its shade goes
    /// smoothly with it, sky light, block light and the shade of the corners round it alike.
    fn move_falling_blocks(&mut self, level: &Level, cam_x: f64, cam_z: f64, a: f32, sink: &mut dyn VolumeSink) {
        // in_falling_bricks marks the bricks of this frame's list alone: last frame's are unmarked, then kept as last.
        for &b in &self.falling_bricks {
            self.in_falling_bricks[b as usize] = false;
        }
        std::mem::swap(&mut self.falling_bricks, &mut self.last_falling_bricks);
        self.falling_bricks.clear();
        self.falling_cam_x = cam_x;
        self.falling_cam_z = cam_z;
        self.falling_light.update(level, self.sky, cam_x, cam_z, a, FALLING_REACH);
        if !self.falling_light.changed() {
            return;
        }

        // The bricks of this frame's places, with the places in each.
        self.falling_order.clear();
        for i in 0..self.falling_light.result_count() {
            let b = brick_of(self.falling_light.result_cell(i));
            self.falling_order.push((b as u16, i as u32));
            if !self.in_falling_bricks[b] {
                self.in_falling_bricks[b] = true;
                self.falling_bricks.push(b as u16);
            }
        }
        self.falling_order.sort_unstable();

        for k in 0..self.falling_bricks.len() {
            let b = self.falling_bricks[k];
            self.send_falling(b, sink);
        }

        for k in 0..self.last_falling_bricks.len() {
            let b = self.last_falling_bricks[k];
            if !self.in_falling_bricks[b as usize] {
                self.send_falling(b, sink);
            }
        }
    }

    /// Sends a brick of the falling blocks' grid to the graphics card: in each cell, how much less sky light and block
    /// light they leave it and how much of it they fill, and nothing elsewhere.
    fn send_falling(&mut self, b: u16, sink: &mut dyn VolumeSink) {
        self.falling_staging.fill(0);
        let first = self.falling_order.partition_point(|&(brick, _)| brick < b);
        for &(brick, i) in &self.falling_order[first..] {
            if brick != b {
                break;
            }
            let cell = self.falling_light.result_cell(i as usize);
            let at = ((cell >> 15 & 15) << 8 | (cell >> 8 & 15) << 4 | cell & 15) as usize * 4;
            let texel = self.falling_light.result_texel(i as usize);
            self.falling_staging[at] = texel as u8;
            self.falling_staging[at + 1] = (texel >> 8) as u8;
            self.falling_staging[at + 2] = (texel >> 16) as u8;
        }
        let (bx, by, bz) = brick_corner(b as usize);
        sink.falling(bx as u32, by as u32, bz as u32, &self.falling_staging);
    }

    /// The light at x, y, z, given as the world has it, with the falling blocks this frame as blocks where they are,
    /// in the part of the place they leave open: for a falling block to be lit as the block it was and will be is
    /// (`fallingLightAt`).
    pub fn falling_light_at(&self, x: i32, y: i32, z: i32, light: i32) -> i32 {
        if (x as f64 + 0.5 - self.falling_cam_x).abs() > FALLING_REACH
            || (z as f64 + 0.5 - self.falling_cam_z).abs() > FALLING_REACH
        {
            return light;
        }
        self.falling_light.light_at(x, y, z, light)
    }

    /// The moving lights spread this frame ([`light_sources::STRIDE`] floats each: x, y, z, level), for tests.
    pub fn moving_lights(&self) -> &[f32] {
        &self.lights[..self.last_light_count * light_sources::STRIDE]
    }

    /// The falling blocks' light this frame, for tests.
    pub fn falling_light(&self) -> &FallingLight {
        &self.falling_light
    }

    /// The block light each cell takes, 1 to 15 (closed), by [`cell_of`]: for tests.
    pub fn costs(&self) -> &[u8] {
        &self.costs
    }

    /// The moving lights' level in each cell, times 16, by [`cell_of`]: for tests.
    pub fn dynamic(&self) -> &[u8] {
        &self.dynamic
    }
}

impl FallingCover for LightVolume {
    fn falling_light_at(&self, x: i32, y: i32, z: i32, light: i32) -> i32 {
        LightVolume::falling_light_at(self, x, y, z, light)
    }
}

/// Whether a block stops light: the falling blocks keep the sky light from the open places under them down to one
/// (`stopsLight`).
pub fn stops_light(id: i32) -> bool {
    TABLES.cost[(id & 255) as usize] == CLOSED
}

/// The block light a block takes, as the game's light engine has it: 1 (air) to 15 (closed) (`cost`).
pub fn cost(id: i32) -> i32 {
    TABLES.cost[(id & 255) as usize] as i32
}

/// The cell the block at x, y, z is in (`cellOf`).
pub fn cell_of(x: i32, y: i32, z: i32) -> i32 {
    (z & (SIZE - 1)) << 15 | y << 8 | x & (SIZE - 1)
}

/// The brick of 16 cells a side a cell is in: `(z >> 4) * 128 + (y >> 4) * 16 + (x >> 4)` of its place in the grid.
fn brick_of(cell: i32) -> usize {
    (cell >> 19 << 7 | (cell >> 12 & 7) << 4 | (cell & (SIZE - 1)) >> 4) as usize
}

/// A brick's least cell, x, y, z in the grid.
fn brick_corner(b: usize) -> (i32, i32, i32) {
    let b = b as i32;
    ((b & 15) << 4, (b >> 4 & 7) << 4, (b >> 7) << 4)
}
