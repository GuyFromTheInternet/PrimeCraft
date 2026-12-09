//! The GPU layer (Java: `net.minecraft.client.renderer.gpu`): one wgpu device and queue for the whole game, a window
//! surface and offscreen targets, and what every draw goes through.
//!
//! - [`RenderSystem`] ([`pipelines`]) replaces the Java `RenderSystem`'s OpenGL state machine: the bind group layouts,
//!   the frame's uniforms and inputs, and a cache of pipelines keyed by the state a draw needs, each made once.
//! - [`state`]: what one draw needs ([`DrawState`]): its pipeline state, its uniforms and its texture, set with
//!   methods named as `RenderSystem`'s were.
//! - [`DrawList`] ([`draw_list`]): draws recorded during a frame and encoded into a render pass, with their vertices
//!   and uniforms uploaded once. The [`crate::tesselator::Tesselator`] draws through it.
//! - [`vertex_layout`]: PrimeCraft's packed 32-byte vertex. [`bindings`]: the bind group layout. Read both before
//!   building a pipeline on the core shaders.
//! - [`SceneTarget`], [`bloom`], [`FullscreenPass`]: the scene's picture, its bloom, and putting the frame together.
//! - [`Mesh`], [`QuadIndexBuffer`], [`matrix`] (the matrix stack on glam), [`FrameUniforms`], [`FrameProfiler`].
//!
//! Unlike the Java renderer's OpenGL context, the device and queue may be used from any thread: mesh workers upload
//! their buffers with `queue.write_buffer` themselves ([`Mesh::upload`]), and only command submission order matters.

pub mod bindings;
pub mod bloom;
pub mod draw_list;
pub mod frame_profiler;
pub mod frame_uniforms;
pub mod fullscreen_pass;
pub mod matrix;
pub mod mesh;
pub mod pipelines;
pub mod quad_index_buffer;
pub mod scene_target;
mod shader;
pub mod state;
mod surface;
mod target;
pub mod test_scene;
pub mod vertex_layout;

pub use bindings::{BindLayouts, FrameInputs, Material};
pub use draw_list::{DrawKind, DrawList, Loads, Mode, RenderTarget};
pub use frame_profiler::FrameProfiler;
pub use frame_uniforms::FrameUniforms;
pub use fullscreen_pass::FullscreenPass;
pub use matrix::MatrixStack;
pub use mesh::Mesh;
pub use pipelines::{PipelineCache, PipelineKey, Program, RenderSystem, TargetFormats, Topology};
pub use quad_index_buffer::QuadIndexBuffer;
pub use scene_target::SceneTarget;
/// Compiles assembled WGSL, naming the file and line of an error: for renderers outside this module that build
/// their own programs (the sky).
pub(crate) use shader::compile as compile_shader;
pub use shader::{PROGRAMS, create_shader_module};
pub use state::{BlendFunc, DrawState, DrawUniforms, MatrixMode, PipelineState};
pub use surface::WindowSurface;
pub use target::{OffscreenTarget, read_texture};
pub use vertex_layout::Vertex;

use std::sync::{Arc, OnceLock};

#[derive(Debug, thiserror::Error)]
pub enum GpuError {
    #[error("PrimeCraft found no graphics adapter it can draw with (Vulkan, DirectX 12 or Metal): {0}")]
    NoAdapter(String),
    #[error("the graphics driver refused a device: {0}")]
    NoDevice(String),
    #[error("cannot draw in the window: {0}")]
    Surface(String),
    #[error("{0}")]
    Shader(String),
    #[error(transparent)]
    Asset(#[from] pc_assets::AssetError),
}

/// What the game draws with, as crash reports show it: set once a device exists.
static DESCRIPTION: OnceLock<String> = OnceLock::new();

/// The adapter the game is drawing with, as "name (backend, driver)", for crash reports; `None` before a device
/// exists. Reading it never touches the GPU, so it is safe while handling a crash.
pub fn describe() -> Option<&'static str> {
    DESCRIPTION.get().map(String::as_str)
}

/// The optional features the renderer uses where the adapter has them, each with a fallback where it does not:
/// - timestamp queries, inside encoders too, for the frame profiler's GPU times (none without them);
/// - rendering to RG11B10 floats, for the glow and the bloom as the Java game kept them (RGBA16F without);
/// - filtering 32-bit floats, for a shadow map of moments as SunShadow kept it (WP16 chooses);
/// - indirect draws starting at any instance, for the terrain's section offsets in a multi-draw (WP14 chooses);
/// - depth clamping and clip distances, for OpenGL's depth to the bit ([`GL_DEPTH`]).
pub const OPTIONAL_FEATURES: wgpu::Features = wgpu::Features::TIMESTAMP_QUERY
    .union(wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS)
    .union(wgpu::Features::RG11B10UFLOAT_RENDERABLE)
    .union(wgpu::Features::FLOAT32_FILTERABLE)
    .union(wgpu::Features::INDIRECT_FIRST_INSTANCE)
    .union(GL_DEPTH);

/// What drawing depth as OpenGL did takes: depth clamping and clip distances. OpenGL's clip space ran from -w to w in
/// depth and glDepthRange(0, 1) made window depth z / w * 0.5 + 0.5 of it; wgpu's runs from 0 to w. Moving a clip
/// position's depth from one to the other gives the same depth but for its last bit, which decides between two faces at
/// one depth (where the two planes of a plant cross), so with these features the programs built with `GL_DEPTH` keep
/// OpenGL's z, a viewport's depth range of 0.5 to 1 works it out as OpenGL did, to the bit, depth clamping takes the
/// place of wgpu's clipping at z = 0, and two clip distances clip at OpenGL's near and far planes.
///
/// One thing differs: what lies between the near plane and about twice as far (z / w below 0) is clamped to a depth of
/// 0.5, where OpenGL gave it 0 to 0.5. That is within a tenth of a block of the eye, in front of everything else either
/// way; only the order of such things among themselves can differ.
pub const GL_DEPTH: wgpu::Features = wgpu::Features::DEPTH_CLIP_CONTROL.union(wgpu::Features::CLIP_DISTANCES);

/// Whether a device draws depth as OpenGL did ([`GL_DEPTH`]).
pub fn gl_depth(device: &wgpu::Device) -> bool {
    device.features().contains(GL_DEPTH)
}

/// The near end of the viewport's depth range for draws through programs built for `device`: 0.5 where they keep
/// OpenGL's z ([`GL_DEPTH`]), 0 where they move it into wgpu's range themselves. The shadow map's programs always do.
pub fn depth_range_near(device: &wgpu::Device) -> f32 {
    if gl_depth(device) { 0.5 } else { 0.0 }
}

/// The device, its queue, and what made them.
pub struct Gpu {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

impl Gpu {
    /// A device for drawing into `window`, and the window's surface. `WGPU_BACKEND` (vulkan, dx12, metal, gl) picks
    /// the backend; otherwise wgpu picks the best one.
    pub fn for_window(window: Arc<winit::window::Window>) -> Result<(Gpu, WindowSurface), GpuError> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let surface = instance.create_surface(window.clone()).map_err(|e| GpuError::Surface(e.to_string()))?;
        let gpu = Self::with_instance(instance, Some(&surface))?;
        let size = window.inner_size();
        let surface = WindowSurface::new(&gpu, surface, size.width, size.height)?;
        Ok((gpu, surface))
    }

    /// A device with no window, for drawing offscreen: the harness, tests, screenshots of worlds nobody watches.
    pub fn headless() -> Result<Gpu, GpuError> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        Self::with_instance(instance, None)
    }

    fn with_instance(instance: wgpu::Instance, surface: Option<&wgpu::Surface<'_>>) -> Result<Gpu, GpuError> {
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: surface,
            apply_limit_buckets: false,
        }))
        .map_err(|e| GpuError::NoAdapter(e.to_string()))?;

        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("PrimeCraft"),
            required_features: adapter.features() & OPTIONAL_FEATURES,
            required_limits: adapter.limits(),
            ..Default::default()
        }))
        .map_err(|e| GpuError::NoDevice(e.to_string()))?;

        device.on_uncaptured_error(Arc::new(|error: wgpu::Error| {
            tracing::error!("GPU error: {error}");
        }));
        device.set_device_lost_callback(|reason, message| {
            tracing::error!("GPU device lost ({reason:?}): {message}");
        });

        let info = adapter.get_info();
        let description = format!("{} ({:?}, {} {})", info.name, info.backend, info.driver, info.driver_info);
        tracing::info!("drawing with {description}");
        let _ = DESCRIPTION.set(description);
        Ok(Gpu { instance, adapter, device, queue })
    }

    /// Whether the device was made with an optional feature (see [`OPTIONAL_FEATURES`]).
    pub fn has(&self, feature: wgpu::Features) -> bool {
        self.device.features().contains(feature)
    }
}
