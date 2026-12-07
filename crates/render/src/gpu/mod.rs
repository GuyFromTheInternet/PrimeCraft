//! The GPU: one wgpu device and queue for the whole game, a window surface to show frames in, shader modules, and
//! offscreen targets.
//!
//! Unlike the Java renderer's OpenGL context, the device and queue may be used from any thread: mesh workers upload
//! their buffers with `queue.write_buffer` themselves, and only command submission order matters.

mod shader;
mod surface;
mod target;

pub use shader::create_shader_module;
pub use surface::WindowSurface;
pub use target::OffscreenTarget;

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

        // Timestamp queries feed the frame profiler where the adapter has them; nothing else is optional yet. A
        // renderer port that needs a feature asks for it here, with a fallback where it is missing.
        let wanted = wgpu::Features::TIMESTAMP_QUERY;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("PrimeCraft"),
            required_features: adapter.features() & wanted,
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
}
