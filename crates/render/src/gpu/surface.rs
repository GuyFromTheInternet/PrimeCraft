use super::{Gpu, GpuError};

/// The window's swap chain: the frames the game draws and the screen shows.
///
/// Its format is a plain (not sRGB) 8-bit one, so the values shaders write reach the screen unchanged, as they did
/// from the Java renderer's default framebuffer: b1.7.3's colours and PrimeCraft's shaders work in display values.
pub struct WindowSurface {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    needs_configure: bool,
}

impl WindowSurface {
    pub(super) fn new(gpu: &Gpu, surface: wgpu::Surface<'static>, width: u32, height: u32) -> Result<Self, GpuError> {
        let mut config = surface
            .get_default_config(&gpu.adapter, width.max(1), height.max(1))
            .ok_or_else(|| GpuError::Surface("the adapter cannot present to this window".into()))?;
        let formats = surface.get_capabilities(&gpu.adapter).formats;
        if let Some(plain) =
            formats.iter().copied().find(|f| f.remove_srgb_suffix() == *f && f.target_pixel_byte_cost() == Some(4))
        {
            config.format = plain;
        }
        config.present_mode = wgpu::PresentMode::AutoVsync;
        // Screenshots read the frame back before it is shown, where the window lets them.
        if surface.get_capabilities(&gpu.adapter).usages.contains(wgpu::TextureUsages::COPY_SRC) {
            config.usage |= wgpu::TextureUsages::COPY_SRC;
        }
        surface.configure(&gpu.device, &config);
        Ok(Self { surface, config, needs_configure: false })
    }

    /// The format frames are drawn in; pipelines that draw to the screen target it.
    pub fn format(&self) -> wgpu::TextureFormat {
        self.config.format
    }

    /// Whether a frame can be read back ([`super::target::read_texture`]) before it is shown, for a screenshot.
    pub fn can_read(&self) -> bool {
        self.config.usage.contains(wgpu::TextureUsages::COPY_SRC)
    }

    pub fn size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }

    /// The window's drawable area changed. A zero size (minimised) is kept until the window comes back.
    pub fn resize(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 && (width, height) != (self.config.width, self.config.height) {
            self.config.width = width;
            self.config.height = height;
            self.needs_configure = true;
        }
    }

    /// Whether a frame waits for the screen's refresh to be shown (VSync): no tearing and no frames the screen has no
    /// time to show, for at most one refresh of delay. Cheap to call every frame; only a change reconfigures.
    pub fn set_vsync(&mut self, vsync: bool) {
        let mode = if vsync { wgpu::PresentMode::AutoVsync } else { wgpu::PresentMode::AutoNoVsync };
        if mode != self.config.present_mode {
            self.config.present_mode = mode;
            self.needs_configure = true;
        }
    }

    /// The next frame to draw into, or `None` if there is none to be had now (minimised, occluded, or the surface had
    /// to be rebuilt); skip the frame then.
    pub fn acquire(&mut self, gpu: &Gpu) -> Option<wgpu::SurfaceTexture> {
        if self.needs_configure {
            self.surface.configure(&gpu.device, &self.config);
            self.needs_configure = false;
        }
        match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) => Some(frame),
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                self.needs_configure = true;
                Some(frame)
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.needs_configure = true;
                None
            }
            other => {
                tracing::debug!("no frame this time: {other:?}");
                None
            }
        }
    }
}
