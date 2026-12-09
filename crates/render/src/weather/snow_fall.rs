//! Falling snow, flake by flake (Java: `client.renderer.SnowFall`), drawn by the graphics card
//! (`shaders/weather/snow.wgsl`): tens of thousands of flakes in two boxes round the camera, a small one thick with
//! flakes near the eye and a larger, sparser one out to some thirty blocks, beyond which the fog stands for the snow.
//! The boxes wrap round as the camera moves, so the flakes lie still in the world as it walks through them. Each
//! flake is made up from its number alone; all this keeps is how far the flakes have fallen and turned, kind by kind,
//! and how far the wind has carried them, moved on each frame, and a map of the columns round the camera: how high the
//! snow falls there and whether it snows there at all.
//!
//! Java noticed a new world by comparing `Level` objects; here its owner calls [`SnowFall::set_level`].

use super::wind::SPEED;
use crate::gpu::{BlendFunc, GpuError, RenderSystem, compile_shader};
use crate::sky::atmosphere::Atmosphere;
use bytemuck::{Pod, Zeroable};
use pc_assets::Assets;
use pc_core::mth;
use pc_world::biome::BiomeBlock;
use pc_world::level::Level;
use pc_world::light::LightLayer;
use std::f64::consts::PI;
use std::sync::LazyLock;

/// How many kinds of flake there are, each falling and turning at its own pace.
pub const KINDS: usize = 16;
/// How fast the air's eddies move on, in radians a tick, in a light wind (quicker in a strong one).
const EDDY: [f32; 3] = [0.011, 0.017, 0.007];
/// The boxes the flakes wrap round in, in blocks, and how many flakes each holds with Fancy graphics (half with Fast).
pub const BOXES: [[f32; 3]; 2] = [[24.0, 20.0, 24.0], [64.0, 36.0, 64.0]];
pub const FLAKES: [u32; 2] = [24576, 32768];
/// Where the falls and the drift wrap round, a whole number of every box's height and width, so that wrapping them
/// moves no flake.
const FALL_WRAP: f64 = 180.0;
const DRIFT_WRAP: f64 = 192.0;
/// The map of columns round the camera: COLUMNS by COLUMNS, by x and z & 63.
pub const COLUMNS: i32 = 64;
/// How many columns are looked at again each tick, in turn, for blocks put down or taken away.
const REFRESH: i32 = 128;
/// How many columns the camera has moved over to are looked at in a tick at most.
const NEW_COLUMNS: i32 = 1024;
const NONE: i64 = i64::MIN;
/// How many chunks' snowiness is kept (Java's access-ordered map of 64).
const SNOWY_CHUNKS: usize = 64;

/// How fast each kind falls, in blocks a tick, and how fast it goes round in its flutter, in radians a tick.
static FALL_TURN: LazyLock<([f32; KINDS], [f32; KINDS])> = LazyLock::new(|| {
    let mut fall = [0.0; KINDS];
    let mut turn = [0.0; KINDS];
    for k in 0..KINDS {
        fall[k] = 0.036 + 0.028 * k as f32 / (KINDS - 1) as f32;
        let t = 0.05 + 0.1 * ((k * 7) % KINDS) as f32 / (KINDS - 1) as f32;
        turn[k] = if k & 1 == 0 { t } else { -t };
    }
    (fall, turn)
});

/// See the module documentation.
pub struct SnowFall {
    /// For each column of the map: how high the snow falls there, and 255 if it snows there.
    columns: Vec<u8>,
    /// Which column of the world each one of the map holds, or NONE.
    held: Vec<i64>,
    columns_changed: bool,
    /// How many columns of the map it snows in.
    snowy_columns: i32,
    refresh_at: i32,
    /// Whether it snows in each column of the chunks looked at lately, most recent last.
    snowy_chunks: Vec<(i64, Box<[bool; 256]>)>,
    biomes: BiomeBlock,
    fallen: [f64; KINDS],
    turned: [f64; KINDS],
    eddies: [f64; 3],
    carried_x: f64,
    carried_z: f64,
    last_time: f64,
    gpu: Option<SnowGpu>,
}

impl Default for SnowFall {
    fn default() -> Self {
        Self::new()
    }
}

impl SnowFall {
    pub fn new() -> Self {
        Self {
            columns: vec![0; (COLUMNS * COLUMNS * 2) as usize],
            held: vec![NONE; (COLUMNS * COLUMNS) as usize],
            columns_changed: true,
            snowy_columns: 0,
            refresh_at: 0,
            snowy_chunks: Vec::with_capacity(SNOWY_CHUNKS + 1),
            biomes: BiomeBlock::new(),
            fallen: [0.0; KINDS],
            turned: [0.0; KINDS],
            eddies: [0.0; 3],
            carried_x: 0.0,
            carried_z: 0.0,
            last_time: f64::NAN,
            gpu: None,
        }
    }

    /// Another world: the map of columns is forgotten (Java's `tick` with a new level).
    pub fn set_level(&mut self) {
        self.held.fill(NONE);
        self.snowy_chunks.clear();
        self.snowy_columns = 0;
        self.columns.fill(0);
        self.columns_changed = true;
    }

    /// `tick`: brings the map of columns up to date round the camera at x, z: first those it has moved over to, then a
    /// few more in turn. Nothing is looked at while nothing falls.
    pub fn tick(&mut self, level: &Level, x: f64, z: f64) {
        if level.get_rain_level(1.0) <= 0.0 {
            return;
        }
        let x0 = mth::floor_f64(x) - COLUMNS / 2;
        let z0 = mth::floor_f64(z) - COLUMNS / 2;
        let mut moved = 0;
        let mut t = 0;
        while t < COLUMNS * COLUMNS && moved < NEW_COLUMNS {
            let wx = x0 + (((t & (COLUMNS - 1)) - x0) & (COLUMNS - 1));
            let wz = z0 + (((t >> 6) - z0) & (COLUMNS - 1));
            if self.held[t as usize] != key(wx, wz) {
                self.look(level, t, wx, wz);
                moved += 1;
            }
            t += 1;
        }
        for _ in 0..REFRESH {
            let t = self.refresh_at;
            self.refresh_at = (t + 1) & (COLUMNS * COLUMNS - 1);
            let wx = x0 + (((t & (COLUMNS - 1)) - x0) & (COLUMNS - 1));
            let wz = z0 + (((t >> 6) - z0) & (COLUMNS - 1));
            self.look(level, t, wx, wz);
        }
    }

    /// `look`: looks at the column of the world at wx, wz for the map's column t.
    fn look(&mut self, level: &Level, t: i32, wx: i32, wz: i32) {
        let mut top = 0;
        let mut snowy = false;
        if level.has_chunk_at(wx, 64, wz) {
            top = level.get_top_solid_block(wx, wz).max(0);
            snowy = self.snowy_at(level, wx, wz);
            self.held[t as usize] = key(wx, wz);
        } else {
            // Not there yet: no snow, and looked at again until it is.
            self.held[t as usize] = NONE;
        }
        let height = top.min(255) as u8;
        let falls = if snowy { 255 } else { 0 };
        let at = (t * 2) as usize;
        if self.columns[at] != height || self.columns[at + 1] != falls {
            self.snowy_columns += snowy as i32 - (self.columns[at + 1] != 0) as i32;
            self.columns[at] = height;
            self.columns[at + 1] = falls;
            self.columns_changed = true;
        }
    }

    /// `snowyAt`: whether it snows in the column x, z, from the biomes of its chunk, kept for the chunks seen lately.
    fn snowy_at(&mut self, level: &Level, x: i32, z: i32) -> bool {
        let chunk = key(x >> 4, z >> 4);
        let i = ((x & 15) * 16 + (z & 15)) as usize;
        if let Some(at) = self.snowy_chunks.iter().position(|(k, _)| *k == chunk) {
            let entry = self.snowy_chunks.remove(at);
            let snowy = entry.1[i];
            self.snowy_chunks.push(entry);
            return snowy;
        }
        level.get_biome_source().get_biome_block(&mut self.biomes, x & !15, z & !15, 16, 16);
        let mut snowy = Box::new([false; 256]);
        for (k, s) in snowy.iter_mut().enumerate() {
            *s = self.biomes.biomes[k].is_snow_covered();
        }
        let answer = snowy[i];
        self.snowy_chunks.push((chunk, snowy));
        if self.snowy_chunks.len() > SNOWY_CHUNKS {
            self.snowy_chunks.remove(0);
        }
        answer
    }

    /// The map's column t: how high the snow falls there and whether it snows there (255) or not (0).
    pub fn column(&self, t: usize) -> (u8, u8) {
        (self.columns[t * 2], self.columns[t * 2 + 1])
    }

    /// The map of columns, two bytes each: how high the snow falls there, and 255 if it snows there.
    pub fn columns(&self) -> &[u8] {
        &self.columns
    }

    /// Which column of the world each one of the map holds (x << 32 | z), or `i64::MIN`.
    pub fn held(&self) -> &[i64] {
        &self.held
    }

    /// How many columns of the map it snows in.
    pub fn snowy_columns(&self) -> i32 {
        self.snowy_columns
    }

    /// How far each kind has fallen and turned, the eddies, and the drift: what the frame hands the flakes.
    pub fn motion(&self) -> ([f64; KINDS], [f64; KINDS], [f64; 3], f64, f64) {
        (self.fallen, self.turned, self.eddies, self.carried_x, self.carried_z)
    }

    /// The first part of `render`: moves the snow on to this frame, for the camera at x, z. Returns whether there is
    /// snow to draw, as much of it as falls (`amount`).
    pub fn advance(&mut self, tick_time: i64, atm: &Atmosphere, x: f64, z: f64, a: f32, amount: f32) -> bool {
        // `level.getTickTime() + a` adds a long to a float, in float: kept, for the same flakes.
        let time = (tick_time as f32 + a) as f64;
        let mut dt = time - self.last_time;
        if !((0.0..=40.0).contains(&dt)) {
            // The first frame, or the clock set: nothing moves.
            dt = 0.0;
        }
        self.last_time = time;
        let strength = atm.air.strength();
        let gust = atm.air.gust_at(x, z, a);
        self.carried_x = (self.carried_x + (atm.wind_x * SPEED * gust) as f64 * dt) % DRIFT_WRAP;
        self.carried_z = (self.carried_z + (atm.wind_z * SPEED * gust) as f64 * dt) % DRIFT_WRAP;
        let (fall, turn) = &*FALL_TURN;
        for k in 0..KINDS {
            self.fallen[k] = (self.fallen[k] + fall[k] as f64 * dt) % FALL_WRAP;
            self.turned[k] = (self.turned[k] + turn[k] as f64 * dt) % (PI * 2.0);
        }
        for j in 0..3 {
            self.eddies[j] = (self.eddies[j] + (EDDY[j] * (0.5 + strength)) as f64 * dt) % (PI * 2.0);
        }
        amount > 0.0 && self.snowy_columns != 0
    }

    /// `render`: moves the snow on to this frame and draws it round the camera at x, y, z (its place at the partial
    /// tick), as much of it as falls (`amount`, 0 to 1): after the world, before the rain, with the depth test on and
    /// nothing written to depth.
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        rs: &mut RenderSystem,
        assets: &Assets,
        level: &Level,
        atm: &Atmosphere,
        x: f64,
        y: f64,
        z: f64,
        a: f32,
        amount: f32,
        fancy: bool,
    ) -> Result<(), GpuError> {
        if !self.advance(level.get_tick_time(), atm, x, z, a, amount) {
            return Ok(());
        }
        if self.gpu.is_none() {
            self.gpu = Some(SnowGpu::new(rs, assets)?);
            self.columns_changed = true;
        }
        let gpu = self.gpu.as_mut().expect("made above");
        if self.columns_changed {
            self.columns_changed = false;
            gpu.upload_columns(&self.columns);
        }
        let fog = rs.get_fog();
        let strength = atm.air.strength();
        let gust = atm.air.gust_at(x, z, a);
        let bx = mth::floor_f64(x);
        let bz = mth::floor_f64(z);
        let by = mth::floor_f64(y);
        let mut u = SnowUniforms {
            model_view: rs.get_model_view().to_cols_array(),
            projection: rs.get_projection().to_cols_array(),
            fog: [fog[0], fog[1], fog[2], fog[3]],
            fog_color: [fog[4], fog[5], fog[6], 0.0],
            eddies: [self.eddies[0] as f32, self.eddies[1] as f32, self.eddies[2] as f32, 0.25 + 1.1 * strength * gust],
            column: [bx & (COLUMNS - 1), bz & (COLUMNS - 1), 0, 0],
            camera_at: [(x - bx as f64) as f32, y as f32, (z - bz as f64) as f32, 0.0],
            light_here: [
                level.get_brightness_layer(LightLayer::Sky, bx, by, bz) as f32,
                level.get_brightness_layer(LightLayer::Block, bx, by, bz) as f32,
                0.0,
                0.0,
            ],
            ..Zeroable::zeroed()
        };
        for k in 0..KINDS {
            u.turned[k / 4][k % 4] = self.turned[k] as f32;
        }
        rs.enable_blend();
        rs.blend_func(BlendFunc { src: wgpu::BlendFactor::One, dst: wgpu::BlendFactor::OneMinusSrcAlpha });
        rs.depth_mask(false);
        let mut first = 0u32;
        for (b, bx3) in BOXES.iter().enumerate() {
            let count = if fancy { FLAKES[b] } else { FLAKES[b] / 2 };
            u.box_ = [bx3[0], bx3[1], bx3[2], amount];
            u.box_camera = [
                wrap(x, bx3[0] as f64) as f32,
                wrap(y, bx3[1] as f64) as f32,
                wrap(z, bx3[2] as f64) as f32,
                first as f32,
            ];
            u.carried =
                [wrap(self.carried_x, bx3[0] as f64) as f32, wrap(self.carried_z, bx3[2] as f64) as f32, 0.0, 0.0];
            for k in 0..KINDS {
                u.fallen[k / 4][k % 4] = wrap(self.fallen[k], bx3[1] as f64) as f32;
            }
            gpu.draw(rs, &u, count);
            first += FLAKES[b];
        }
        rs.depth_mask(true);
        rs.blend_func(BlendFunc::ALPHA);
        Ok(())
    }
}

/// `key`: a column packed in a long.
fn key(x: i32, z: i32) -> i64 {
    (x as i64) << 32 | (z as i64 & 0xFFFF_FFFF)
}

/// `wrap`: v modulo size, 0 to size.
fn wrap(v: f64, size: f64) -> f64 {
    v - (v / size).floor() * size
}

/// The snow's uniforms (`Snow` in snow.wgsl, field for field).
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct SnowUniforms {
    pub model_view: [f32; 16],
    pub projection: [f32; 16],
    pub fog: [f32; 4],
    pub fog_color: [f32; 4],
    pub box_: [f32; 4],
    pub box_camera: [f32; 4],
    pub carried: [f32; 4],
    pub fallen: [[f32; 4]; 4],
    pub turned: [[f32; 4]; 4],
    pub eddies: [f32; 4],
    pub column: [i32; 4],
    pub camera_at: [f32; 4],
    pub light_here: [f32; 4],
}

const _: () = assert!(std::mem::size_of::<SnowUniforms>() == 400);

/// The snow's program, its layouts, its slots of uniforms, the map of columns on the card, and its pipelines.
struct SnowGpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    module: wgpu::ShaderModule,
    layout: wgpu::PipelineLayout,
    uniform_buffer: wgpu::Buffer,
    uniform_group: wgpu::BindGroup,
    slot_size: u64,
    slot: u64,
    columns: wgpu::Texture,
    columns_group: wgpu::BindGroup,
    pipelines: Vec<(PipelineKey, wgpu::RenderPipeline)>,
}

/// Slots of uniforms before what was drawn with them is submitted: two boxes a frame, two eyes with anaglyph.
const SLOTS: u64 = 16;

/// What a pipeline is made for: the target's formats and the state OpenGL had.
#[derive(Clone, Copy, Debug, PartialEq)]
struct PipelineKey {
    color: wgpu::TextureFormat,
    glow: Option<wgpu::TextureFormat>,
    depth: Option<wgpu::TextureFormat>,
    depth_test: Option<wgpu::CompareFunction>,
    color_mask: wgpu::ColorWrites,
    glow_mask: bool,
}

impl SnowGpu {
    fn new(rs: &mut RenderSystem, assets: &Assets) -> Result<Self, GpuError> {
        let device = rs.device.clone();
        // OpenGL's depth where the device can (crate::gpu::GL_DEPTH), as the core programs have it.
        let flags: &[&str] = if crate::gpu::gl_depth(&device) { &["GL_DEPTH"] } else { &[] };
        let source = pc_assets::shader_source::ShaderSource::load(assets, "weather/snow.wgsl", flags)?;
        let module = compile_shader(&device, "weather/snow.wgsl", &source)?;
        let snow_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("snow uniforms"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<SnowUniforms>() as u64),
                },
                count: None,
            }],
        });
        let columns_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("snow columns"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("snow"),
            bind_group_layouts: &[Some(&rs.layouts.frame), Some(&snow_layout), Some(&columns_layout)],
            immediate_size: 0,
        });
        let align = device.limits().min_uniform_buffer_offset_alignment as u64;
        let slot_size = (std::mem::size_of::<SnowUniforms>() as u64).div_ceil(align) * align;
        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("snow uniforms"),
            size: slot_size * SLOTS,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let uniform_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("snow uniforms"),
            layout: &snow_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &uniform_buffer,
                    offset: 0,
                    size: wgpu::BufferSize::new(std::mem::size_of::<SnowUniforms>() as u64),
                }),
            }],
        });
        let columns = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("snow columns"),
            size: wgpu::Extent3d { width: COLUMNS as u32, height: COLUMNS as u32, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rg8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = columns.create_view(&wgpu::TextureViewDescriptor::default());
        let columns_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("snow columns"),
            layout: &columns_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) }],
        });
        Ok(Self {
            queue: rs.queue.clone(),
            device,
            module,
            layout,
            uniform_buffer,
            uniform_group,
            slot_size,
            slot: 0,
            columns,
            columns_group,
            pipelines: Vec::new(),
        })
    }

    fn upload_columns(&self, columns: &[u8]) {
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.columns,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            columns,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(COLUMNS as u32 * 2), rows_per_image: None },
            wgpu::Extent3d { width: COLUMNS as u32, height: COLUMNS as u32, depth_or_array_layers: 1 },
        );
    }

    fn pipeline(&mut self, key: PipelineKey) -> wgpu::RenderPipeline {
        if let Some((_, p)) = self.pipelines.iter().find(|(k, _)| *k == key) {
            return p.clone();
        }
        let blend = Some(BlendFunc { src: wgpu::BlendFactor::One, dst: wgpu::BlendFactor::OneMinusSrcAlpha }.state());
        let targets = [
            Some(wgpu::ColorTargetState { format: key.color, blend, write_mask: key.color_mask }),
            key.glow.map(|format| wgpu::ColorTargetState {
                format,
                blend,
                write_mask: if key.glow_mask { key.color_mask } else { wgpu::ColorWrites::empty() },
            }),
        ];
        let targets = if key.glow.is_some() { &targets[..] } else { &targets[..1] };
        // Into the scene target (the one with a glow buffer), drawn upside down as OpenGL's window had it (core.wgsl's
        // toWgpuClip). The flakes are not culled, so which way round they turn does not matter.
        let constants: &[(&str, f64)] = if key.glow.is_some() { &[("glWindow", 1.0)] } else { &[] };
        let compilation_options = wgpu::PipelineCompilationOptions { constants, ..Default::default() };
        let pipeline = self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("weather/snow.wgsl"),
            layout: Some(&self.layout),
            vertex: wgpu::VertexState {
                module: &self.module,
                entry_point: Some("vs_main"),
                compilation_options: compilation_options.clone(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                unclipped_depth: crate::gpu::gl_depth(&self.device),
                ..Default::default()
            },
            depth_stencil: key.depth.map(|format| wgpu::DepthStencilState {
                format,
                depth_write_enabled: Some(false),
                depth_compare: Some(key.depth_test.unwrap_or(wgpu::CompareFunction::Always)),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &self.module,
                entry_point: Some("fs_main"),
                compilation_options,
                targets,
            }),
            multiview_mask: None,
            cache: None,
        });
        self.pipelines.push((key, pipeline.clone()));
        pipeline
    }

    /// Draws `count` flakes with these uniforms into the bound target, after everything drawn so far.
    fn draw(&mut self, rs: &mut RenderSystem, uniforms: &SnowUniforms, count: u32) {
        let Some(target) = rs.target().cloned() else { return };
        let state = rs.pipeline_state();
        let pipeline = self.pipeline(PipelineKey {
            color: target.formats.color,
            glow: target.formats.glow,
            depth: target.formats.depth,
            depth_test: state.depth_test,
            color_mask: state.color_mask,
            glow_mask: state.glow_mask,
        });
        if self.slot == SLOTS {
            rs.submit();
            self.slot = 0;
        }
        let offset = self.slot * self.slot_size;
        self.slot += 1;
        self.queue.write_buffer(&self.uniform_buffer, offset, bytemuck::bytes_of(uniforms));
        let device = rs.device.clone();
        let layouts = rs.layouts.clone();
        let frame_group = rs.inputs().bind_group(&device, &layouts).clone();
        let [x, y, width, height] = rs.get_viewport();
        rs.profiler.draw(4 * count as u64);
        let encoder = rs.encoder();
        let glow = target.glow.as_ref().map(|view| wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
        });
        let depth = target.depth.as_ref().map(|view| wgpu::RenderPassDepthStencilAttachment {
            view,
            depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }),
            stencil_ops: None,
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("snow"),
            color_attachments: &[
                Some(wgpu::RenderPassColorAttachment {
                    view: &target.color,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                }),
                glow,
            ],
            depth_stencil_attachment: depth,
            ..Default::default()
        });
        let width = width.min(target.width.saturating_sub(x));
        let height = height.min(target.height.saturating_sub(y));
        if width == 0 || height == 0 {
            return;
        }
        let near = crate::gpu::depth_range_near(&self.device);
        pass.set_viewport(x as f32, y as f32, width as f32, height as f32, near, 1.0);
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &frame_group, &[]);
        pass.set_bind_group(1, &self.uniform_group, &[offset as u32]);
        pass.set_bind_group(2, &self.columns_group, &[]);
        pass.draw(0..4, 0..count);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_fall_and_turn_as_the_java_makes_them() {
        let (fall, turn) = &*FALL_TURN;
        assert_eq!(fall[0], 0.036);
        assert_eq!(fall[15], 0.036 + 0.028);
        assert!(turn[0] > 0.0 && turn[1] < 0.0);
    }

    #[test]
    fn wrap_stays_within_the_box() {
        assert_eq!(wrap(-1.0, 24.0), 23.0);
        assert_eq!(wrap(25.0, 24.0), 1.0);
    }
}
