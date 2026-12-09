//! The shadows of the sun, and of the moon by night (Java: `client.renderer.SunShadow`). Each frame the world round
//! the camera and everything in it is drawn from the light's side into a map of how far the light gets
//! (`shadow.wgsl`); that is blurred over a block (`shadow/moments.wgsl`, `shadow/blur.wgsl`) into a map of the mean
//! of how far it gets and of its square, from which core.wgsl works out for each pixel how much of the light reaches
//! the point it shows, at any depth (a variance shadow map). It reads the map once, a little out from the surface, and
//! gets the share of the light over the block round the point: the shadows are soft, as b1.7.3's smooth light is, and
//! they glide over the faces they fall on as the sun goes over and as anything that casts one moves. Plants, torches
//! and fire cast none (see `DrawState::set_terrain`).
//!
//! The map looks straight down the light's way, and holds still as the sun goes over but for what the sun's going
//! over moves. Each texel of it is a point of the world, in or out of shadow, and as the sun goes over the edges of
//! blocks cross texels, each of which then goes over from one to the other at once; the blur shares that out over a
//! block, so that the light round there changes by a sliver of what it changes by in all. Two things keep the slivers
//! thin and apart, so that the shadows do not flicker as the sun goes over:
//! - The map is turned about the light's way by [`turn`], so that no edge of a block lies along its rows or its
//!   columns: the edges running east and west, which are those the sun's going over moves across the map, would else
//!   cross a whole row of texels at once. Turned so, they cross them one at a time.
//! - It is drawn four times as fine as it is read, and each texel read is the mean of sixteen.
//!
//! Its texels stay put in the world as the camera moves, and are the same size all day. As the sun goes over, the map
//! turns about a point that keeps up with the camera (the anchor), so that what is near slides across its texels
//! slowly wherever in the world the camera is. It reaches as far as the terrain is drawn, up to [`MAX_REACH`] blocks
//! either way, and everything up to 128 high in that, and takes in more toward the light, where a mountain may stand
//! that shades what is near.
//!
//! **Without 32-bit float filtering** (`wgpu::Features::FLOAT32_FILTERABLE`, which every desktop GPU wgpu draws on has)
//! the map of moments cannot be read smoothly, and nothing casts shadows: the frame says so, as it does in the Nether,
//! and the shaders go by how open the sky is above.

use crate::culling::Culler;
use crate::gpu::draw_list::RenderTarget;
use crate::gpu::frame_profiler::SHADOW;
use crate::gpu::{FrameUniforms, MatrixMode, RenderSystem, matrix};
use crate::level_renderer::{LevelRenderer, ShadowCasters};
use crate::sky::atmosphere::Atmosphere;
use crate::texture::stitcher::StitcherError;
use crate::textures::Textures;
use glam::Mat4;
use pc_assets::Assets;
use pc_assets::shader_source::ShaderSource;
use pc_core::Aabb;
use std::sync::LazyLock;
use std::time::Instant;

/// The map's size in texels, each way.
pub const SIZE: u32 = 4096;
/// The blurred map's size: each texel of it is the mean of a square of the map's.
pub const BLURRED: u32 = 1024;
pub const MAX_REACH: f32 = 128.0;
const MIN_REACH: f32 = 48.0;
/// How much further toward the light than the reach what casts shadows is drawn, in blocks.
const BEYOND: f32 = 96.0;
/// The lowest the light is taken to stand, as the sine of its height: from lower down the shadows would stretch
/// further than the map reaches, and they hardly show by then.
const LOWEST: f32 = 0.06;
/// The depth of the map: sixteen bits are enough, the box being at most some 400 blocks deep.
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth16Unorm;
const MOMENTS_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg32Float;

/// `TURN`, `COS_TURN` and `SIN_TURN`: how far the map is turned about the light's way, in degrees, the angle whose
/// tangent is the square of the golden ratio's inverse, so that along an edge of a block the texels it crosses lie as
/// evenly apart from it as can be, and go over one by one as it moves; and its cosine and sine.
static TURN: LazyLock<(f32, f32, f32)> = LazyLock::new(|| {
    let turn = pc_core::java::atan((3.0 - 5.0f64.sqrt()) / 2.0).to_degrees() as f32;
    let rad = (turn as f64).to_radians();
    (turn, pc_core::java::cos(rad) as f32, pc_core::java::sin(rad) as f32)
});

/// The angle the map is turned by about the light's way, in degrees (`TURN`).
pub fn turn() -> f32 {
    TURN.0
}

/// The light's box relative to the camera, in the map's axes: u and v across the light's way (the world's x, and
/// across that and the light's way, turned by [`turn`]), z toward the light. Everything in it is drawn into the map,
/// and it is the culler of that drawing (`isVisible`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShadowBox {
    pub u0: f32,
    pub u1: f32,
    pub v0: f32,
    pub v1: f32,
    pub z0: f32,
    pub z1: f32,
    /// Toward the light, in the world's y and z (the sun goes over in the y-z plane).
    pub ly: f32,
    pub lz: f32,
    pub cam_x: f64,
    pub cam_y: f64,
    pub cam_z: f64,
}

impl Culler for ShadowBox {
    /// Whether a box in the world is in the light's box, so that it may cast a shadow on what is drawn.
    fn is_visible(&self, bb: &Aabb) -> bool {
        let px0 = (bb.x0 - self.cam_x) as f32;
        let px1 = (bb.x1 - self.cam_x) as f32;
        let py0 = (bb.y0 - self.cam_y) as f32;
        let py1 = (bb.y1 - self.cam_y) as f32;
        let pz0 = (bb.z0 - self.cam_z) as f32;
        let pz1 = (bb.z1 - self.cam_z) as f32;
        // Toward the light, ly y + lz z, at the box's corners in y and z.
        let b0 = self.ly * py0 + self.lz * pz0;
        let b1 = self.ly * py0 + self.lz * pz1;
        let b2 = self.ly * py1 + self.lz * pz0;
        let b3 = self.ly * py1 + self.lz * pz1;
        if b0.max(b1).max(b2.max(b3)) < self.z0 || b0.min(b1).min(b2.min(b3)) > self.z1 {
            return false;
        }

        // Across the light's way, lz y - ly z, at the same corners; then the box round them turned into u and v.
        let a0 = self.lz * py0 - self.ly * pz0;
        let a1 = self.lz * py0 - self.ly * pz1;
        let a2 = self.lz * py1 - self.ly * pz0;
        let a3 = self.lz * py1 - self.ly * pz1;
        let across0 = a0.min(a1).min(a2.min(a3));
        let across1 = a0.max(a1).max(a2.max(a3));
        // u = cos x - sin across, v = sin x + cos across, the turn being between 0 and 90 degrees.
        let (_, cos, sin) = *TURN;
        let low_u = cos * px0 - sin * across1;
        let high_u = cos * px1 - sin * across0;
        let low_v = sin * px0 + cos * across0;
        let high_v = sin * px1 + cos * across1;
        high_u >= self.u0 && low_u <= self.u1 && high_v >= self.v0 && low_v <= self.v1
    }

    fn prepare(&mut self, _x: f64, _y: f64, _z: f64) {}
}

/// The light's place and the map's box for a frame: what [`SunShadow::fit`] works out before drawing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShadowFit {
    pub bounds: ShadowBox,
    /// How far the map is turned about the world's x, toward the light, in degrees.
    pub angle: f32,
    /// Half the box across the light's way, in blocks, before it is kept to whole texels.
    pub half_u: f32,
    pub half_v: f32,
    /// How far the terrain is drawn, kept between 48 and 128 blocks.
    pub reach: f32,
}

/// The textures and passes that draw and blur the map.
struct ShadowGpu {
    target: RenderTarget,
    blurred: wgpu::TextureView,
    moments: wgpu::ComputePipeline,
    blur: wgpu::ComputePipeline,
    /// Moments of the map into `blurred`, along the rows into the half-blurred map, along the columns back.
    groups: [wgpu::BindGroup; 3],
    params: [wgpu::Buffer; 3],
}

/// Where the map is from frame to frame, on the CPU: the light's way and the map's box round the camera, kept to whole
/// texels from an anchor that follows the camera, and the matrix from a point relative to the camera to the map. The
/// part of `SunShadow.render` before it draws.
#[derive(Clone, Debug, Default)]
pub struct ShadowFitter {
    fit: ShadowFit,
    to_map: Mat4,
    /// The point the map's texels are reckoned from, and so the point it turns about as the sun goes over: it keeps
    /// up with the camera, but only by whole texels across the light's way, so that the texels stay where they are
    /// as it moves, and by any length along it, which they lie along. The half size of the map's box it was set for,
    /// and whether it was set at all, with the light the way it now is (sun or moon).
    pub anchor_x: f64,
    pub anchor_y: f64,
    pub anchor_z: f64,
    anchor_size: f32,
    anchor_sign: f32,
}

/// See the module documentation.
pub struct SunShadow {
    gpu: Option<ShadowGpu>,
    /// Whether the moments are bound in the frame's inputs.
    bound: bool,
    fitter: ShadowFitter,
    // What the shadows cost, for the debug screen: the chunks drawn into the map last frame, and the time the graphics
    // card (from the frame profiler, while it times the graphics card) and this thread took over the map a frame, in
    // milliseconds, smoothed over frames.
    chunks_drawn: usize,
    gpu_time: f32,
    cpu_time: f32,
}

impl SunShadow {
    /// Makes the map, its blurred maps and the passes that blur it. Without 32-bit float filtering there are none, and
    /// nothing casts shadows (see the module documentation).
    pub fn new(rs: &RenderSystem, assets: &Assets) -> Result<Self, crate::gpu::GpuError> {
        let gpu = if rs.device.features().contains(wgpu::Features::FLOAT32_FILTERABLE) {
            Some(ShadowGpu::new(rs, assets)?)
        } else {
            tracing::warn!("the graphics card cannot filter 32-bit floats: the sun casts no shadows");
            None
        };
        Ok(Self { gpu, bound: false, fitter: ShadowFitter::new(), chunks_drawn: 0, gpu_time: 0.0, cpu_time: 0.0 })
    }

    /// Whether this device draws the shadows at all.
    pub fn is_supported(&self) -> bool {
        self.gpu.is_some()
    }

    /// A line for the debug screen: what the sun's shadows cost (`gatherStats`).
    pub fn gather_stats(&self) -> String {
        format!("S: {} chunks, {:.2} ms gpu, {:.2} ms cpu", self.chunks_drawn, self.gpu_time, self.cpu_time)
    }

    /// The way toward the light the map was last drawn from, in the world's y: from the sun by day and the moon by
    /// night, never lower than 0.06 (`lightY`). The sun goes over in the y-z plane, so the way has no x.
    pub fn light_y(&self) -> f32 {
        self.fitter.fit.bounds.ly
    }

    /// The way toward the light the map was last drawn from, in the world's z (`lightZ`).
    pub fn light_z(&self) -> f32 {
        self.fitter.fit.bounds.lz
    }

    /// Where the map was last put.
    pub fn fitter(&self) -> &ShadowFitter {
        &self.fitter
    }

    /// How many sections of terrain were drawn into the map last frame.
    pub fn chunks_drawn(&self) -> usize {
        self.chunks_drawn
    }

    /// Draws the shadow map for the frame about to be drawn, with the camera at x, y, z and the atmosphere prepared,
    /// blurs it, and tells the shaders how to read it (the frame's `shadow` and `shadowInfo`, sent with its next
    /// upload); with no sky over the world (the Nether), tells them there are no shadows (`render`). Puts back the
    /// target that was bound, the matrices and the state as they were. Times itself as the profiler's shadow section.
    ///
    /// [`LevelRenderer::render_shadow_casters`] draws what casts shadows: the terrain, and given `casters` the entities
    /// within [`ShadowFit::reach`] and the block entities, at partial tick `a`.
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        rs: &mut RenderSystem,
        renderer: &mut LevelRenderer,
        textures: &mut Textures,
        atmosphere: &Atmosphere,
        sky: bool,
        x: f64,
        y: f64,
        z: f64,
        a: f32,
        casters: Option<&mut ShadowCasters<'_>>,
    ) -> Result<usize, StitcherError> {
        rs.begin_section(SHADOW);
        let start = Instant::now();
        self.read_gpu_time(rs);
        if !self.bound {
            let view = self.gpu.as_ref().map(|g| g.blurred.clone());
            rs.inputs().set_shadow_moments(view);
            self.bound = true;
        }
        if !sky || self.gpu.is_none() {
            rs.frame.set(FrameUniforms::SHADOW_INFO, 1.0, 0.0, 0.0, 1.0);
            self.chunks_drawn = 0;
            rs.end_section(SHADOW);
            return Ok(0);
        }

        let reach = renderer.get_terrain_reach();
        let fit = self.fitter.fit(atmosphere.sun_height, atmosphere.sun_y, atmosphere.sun_z, x, y, z, reach);
        let b = fit.bounds;
        let gpu = self.gpu.as_ref().expect("checked above");
        let outer = rs.target().cloned();
        rs.bind_target(&gpu.target);
        rs.begin_shadow_pass(SIZE);
        rs.clear(false, true);
        rs.matrix_mode(MatrixMode::Projection);
        rs.push_matrix();
        rs.load_identity();
        rs.ortho(b.u0 as f64, b.u1 as f64, b.v0 as f64, b.v1 as f64, -b.z1 as f64, -b.z0 as f64);
        rs.matrix_mode(MatrixMode::ModelView);
        rs.push_matrix();
        rs.load_identity();
        rs.rotate(turn(), 0.0, 0.0, 1.0);
        rs.rotate(fit.angle, 1.0, 0.0, 0.0);
        let drawn = renderer.render_shadow_casters(rs, textures, &b, x, y, z, fit.reach, a, casters);
        rs.matrix_mode(MatrixMode::Projection);
        rs.pop_matrix();
        rs.matrix_mode(MatrixMode::ModelView);
        rs.pop_matrix();
        rs.end_shadow_pass();
        if let Some(outer) = outer {
            rs.bind_target(&outer);
        }
        self.chunks_drawn = *drawn.as_ref().unwrap_or(&0);
        let blurred = BLURRED as f32;
        gpu.blur(rs, b.z1 - b.z0, blurred / (2.0 * fit.half_u), blurred / (2.0 * fit.half_v));
        rs.frame.set_matrix(FrameUniforms::SHADOW, &self.fitter.to_map);
        rs.frame.set(FrameUniforms::SHADOW_INFO, b.z1 - b.z0, 1.0, b.ly, b.lz);
        self.cpu_time += (start.elapsed().as_secs_f32() * 1000.0 - self.cpu_time) * 0.05;
        rs.end_section(SHADOW);
        drawn
    }

    /// The graphics card's time over the map, from the frame profiler's record of a frame whose answers are in.
    fn read_gpu_time(&mut self, rs: &RenderSystem) {
        let profiler = &rs.profiler;
        let frame = profiler.current_frame();
        if profiler.gpu_enabled() && frame > 8 && profiler.has_gpu_record(frame - 8) {
            let ms = profiler.gpu_nanos(frame - 8, SHADOW) as f32 / 1.0e6;
            self.gpu_time += (ms - self.gpu_time) * 0.05;
        }
    }
}

impl ShadowFitter {
    pub fn new() -> Self {
        Self { to_map: Mat4::IDENTITY, ..Self::default() }
    }

    /// The light's box and the map's place, as last worked out.
    pub fn last_fit(&self) -> &ShadowFit {
        &self.fit
    }

    /// From a point relative to the camera to the map, x, y and depth 0 to 1, as last worked out (the frame's
    /// `shadow`).
    pub fn to_map(&self) -> &Mat4 {
        &self.to_map
    }

    /// Works out the light's way and the map's box for the camera at x, y, z, from the sun's height and direction (the
    /// atmosphere's `sunHeight`, `sunY` and `sunZ`) and how far the terrain reaches; moves the anchor, and makes the
    /// matrix from a point relative to the camera to the map. The part of `render` before it draws.
    #[allow(clippy::too_many_arguments)]
    pub fn fit(
        &mut self,
        sun_height: f32,
        sun_y: f32,
        sun_z: f32,
        x: f64,
        y: f64,
        z: f64,
        terrain_reach: f32,
    ) -> ShadowFit {
        let (turn, cos_turn, sin_turn) = *TURN;
        // The light that lights the world casts the shadows: the sun by day, the moon by night, as WorldLight has it.
        let sign = if sun_height >= 0.0 { 1.0f32 } else { -1.0 };
        let mut ly = sun_y * sign;
        let mut lz = sun_z * sign;
        let length = ((ly * ly + lz * lz) as f64).sqrt() as f32;
        ly /= length;
        lz /= length;
        if ly < LOWEST {
            lz = (((1.0 - LOWEST * LOWEST) as f64).sqrt() as f32).copysign(lz);
            ly = LOWEST;
        }

        let d = MIN_REACH.max(MAX_REACH.min(terrain_reach));
        let az = lz.abs();
        // Before the map is turned: across, the world's x as far as the reach; along the light's way across (lz y -
        // ly z), whatever of the world up to 128 high within the reach, about the point under the camera 64 high, for
        // the sun anywhere over, so that the texels are the same size all day. Turned, the box round that.
        let w = d;
        let h = ((64.0f32 * 64.0 + d * d) as f64).sqrt() as f32 + 2.0;
        let half_u = w * cos_turn + h * sin_turn;
        let half_v = w * sin_turn + h * cos_turn;
        // Kept to whole texels of the blurred map, so that the same blocks fall into each of them as the camera moves:
        // the corner at whole texels in the turned axes, from the anchor. The map's axes in the world: u = (c, -s lz,
        // s ly), v = (s, c lz, -c ly), toward the light (0, ly, lz).
        let texel_u = 2.0 * half_u as f64 / BLURRED as f64;
        let texel_v = 2.0 * half_v as f64 / BLURRED as f64;
        let ux = cos_turn as f64;
        let uy = (-sin_turn * lz) as f64;
        let uz = (sin_turn * ly) as f64;
        let vx = sin_turn as f64;
        let vy = (cos_turn * lz) as f64;
        let vz = (-cos_turn * ly) as f64;
        let dx = x - self.anchor_x;
        let dy = y - self.anchor_y;
        let dz = z - self.anchor_z;
        if self.anchor_size != half_u || self.anchor_sign != sign || dx * dx + dy * dy + dz * dz > 32.0 * 32.0 {
            // Set afresh: at first, after a jump, or when the map's size or the light changes.
            self.anchor_x = x;
            self.anchor_y = y;
            self.anchor_z = z;
            self.anchor_size = half_u;
            self.anchor_sign = sign;
        } else {
            // Moved up to the camera by whole texels across the light's way and all the way along it.
            let steps = ((dx * ux + dy * uy + dz * uz) / texel_u).round_ties_even() * texel_u;
            let steps_v = ((dx * vx + dy * vy + dz * vz) / texel_v).round_ties_even() * texel_v;
            let along = dy * ly as f64 + dz * lz as f64;
            self.anchor_x += steps * ux + steps_v * vx;
            self.anchor_y += steps * uy + steps_v * vy + along * ly as f64;
            self.anchor_z += steps * uz + steps_v * vz + along * lz as f64;
        }

        let dx = x - self.anchor_x;
        let dy = y - self.anchor_y;
        let dz = z - self.anchor_z;
        let own_u = dx * ux + dy * uy + dz * uz;
        let own_v = dx * vx + dy * vy + dz * vz;
        // The middle of the box across the light's way: the point under the camera 64 high.
        let middle_u = own_u + (64.0 - y) * uy;
        let middle_v = own_v + (64.0 - y) * vy;
        let u0 = (((middle_u - half_u as f64) / texel_u).floor() * texel_u - own_u) as f32;
        let u1 = u0 + 2.0 * half_u;
        let v0 = (((middle_v - half_v as f64) / texel_v).floor() * texel_v - own_v) as f32;
        let v1 = v0 + 2.0 * half_v;
        // Toward the light: from the deepest point reached to past the highest, and on toward the light.
        let zc = (ly as f64 * (64.0 - y)) as f32;
        let hz = ly * 64.0 + az * d;
        let z0 = zc - hz - 2.0;
        let z1 = zc + hz + BEYOND;
        let angle = pc_core::java::atan2(ly as f64, lz as f64).to_degrees() as f32;

        // From a point relative to the camera to the map: the same view and box, then x and y from -1..1 to the map's
        // u and v, 0..1, v down the map as its rows go (depth is 0..1 already).
        let mut m = Mat4::IDENTITY;
        matrix::translate(&mut m, 0.5, 0.5, 0.0);
        matrix::scale(&mut m, 0.5, -0.5, 1.0);
        matrix::ortho(&mut m, u0 as f64, u1 as f64, v0 as f64, v1 as f64, -z1 as f64, -z0 as f64);
        matrix::rotate(&mut m, turn, 0.0, 0.0, 1.0);
        matrix::rotate(&mut m, angle, 1.0, 0.0, 0.0);
        self.to_map = m;

        self.fit = ShadowFit {
            bounds: ShadowBox { u0, u1, v0, v1, z0, z1, ly, lz, cam_x: x, cam_y: y, cam_z: z },
            angle,
            half_u,
            half_v,
            reach: d,
        };
        self.fit
    }
}

impl ShadowGpu {
    fn new(rs: &RenderSystem, assets: &Assets) -> Result<Self, crate::gpu::GpuError> {
        let device = &rs.device;
        let texture = |label, size, format, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        use wgpu::TextureUsages as U;
        let depth = texture("sun shadow map", SIZE, DEPTH_FORMAT, U::RENDER_ATTACHMENT | U::TEXTURE_BINDING);
        let blurred = texture("sun shadow moments", BLURRED, MOMENTS_FORMAT, U::STORAGE_BINDING | U::TEXTURE_BINDING);
        let half = texture(
            "sun shadow moments, half blurred",
            BLURRED,
            MOMENTS_FORMAT,
            U::STORAGE_BINDING | U::TEXTURE_BINDING,
        );
        let view = |t: &wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor::default());
        let (depth_view, blurred_view, half_view) = (view(&depth), view(&blurred), view(&half));
        let target = RenderTarget::depth_only((depth_view.clone(), DEPTH_FORMAT), SIZE, SIZE);

        let compile = |file: &str| -> Result<wgpu::ShaderModule, crate::gpu::GpuError> {
            crate::gpu::compile_shader(device, file, &ShaderSource::load(assets, file, &[])?)
        };
        let storage = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::StorageTexture {
                access: wgpu::StorageTextureAccess::WriteOnly,
                format: MOMENTS_FORMAT,
                view_dimension: wgpu::TextureViewDimension::D2,
            },
            count: None,
        };
        let uniform = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: wgpu::BufferSize::new(16),
            },
            count: None,
        };
        let input = |sample_type| wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Texture {
                sample_type,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let moments_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shadow moments"),
            entries: &[input(wgpu::TextureSampleType::Depth), storage(1), uniform(2)],
        });
        let blur_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shadow blur"),
            entries: &[input(wgpu::TextureSampleType::Float { filterable: false }), storage(1), uniform(2)],
        });
        let pipeline = |label, layout: &wgpu::BindGroupLayout, module: &wgpu::ShaderModule| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[Some(layout)],
                immediate_size: 0,
            });
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                module,
                entry_point: Some("main"),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let moments = pipeline("shadow moments", &moments_layout, &compile("shadow/moments.wgsl")?);
        let blur = pipeline("shadow blur", &blur_layout, &compile("shadow/blur.wgsl")?);
        let params: [wgpu::Buffer; 3] = std::array::from_fn(|_| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("shadow blur parameters"),
                size: 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        let group = |layout, from: &wgpu::TextureView, to: &wgpu::TextureView, params: &wgpu::Buffer| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("shadow blur"),
                layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(from) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(to) },
                    wgpu::BindGroupEntry { binding: 2, resource: params.as_entire_binding() },
                ],
            })
        };
        let groups = [
            group(&moments_layout, &depth_view, &blurred_view, &params[0]),
            group(&blur_layout, &blurred_view, &half_view, &params[1]),
            group(&blur_layout, &half_view, &blurred_view, &params[2]),
        ];
        Ok(Self { target, blurred: blurred_view, moments, blur, groups, params })
    }

    /// Blurs the map over a block, `block_u` and `block_v` texels of the blurred map each way, `range` being how many
    /// blocks its depth spans: the mean of how far the light gets and of its square over each square of texels the
    /// blurred map has one for, then blurred along the rows, then along the columns (`blur`).
    fn blur(&self, rs: &mut RenderSystem, range: f32, block_u: f32, block_v: f32) {
        let values: [[f32; 4]; 3] = [
            [range, 0.0, 0.0, 0.0],
            [range, block_u, f32::from_bits(1), 0.0],
            [range, block_v, f32::from_bits(0), 0.0],
        ];
        for (buffer, v) in self.params.iter().zip(values) {
            rs.queue.write_buffer(buffer, 0, bytemuck::cast_slice(&v));
        }
        let groups = BLURRED.div_ceil(16);
        let encoder = rs.encoder();
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("sun shadow blur"),
            timestamp_writes: None,
        });
        for (i, group) in self.groups.iter().enumerate() {
            pass.set_pipeline(if i == 0 { &self.moments } else { &self.blur });
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(groups, groups, 1);
        }
    }
}
