use super::Gpu;
use pc_assets::RgbaImage;

/// A texture to draw into instead of the window, which can be read back: screenshots, the harness, tests.
pub struct OffscreenTarget {
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub width: u32,
    pub height: u32,
}

impl OffscreenTarget {
    /// The format offscreen frames use; the same kind of plain 8-bit format as the window's.
    pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

    pub fn new(gpu: &Gpu, width: u32, height: u32) -> Self {
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("offscreen frame"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: Self::FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Self { texture, view, width, height }
    }

    /// Reads the frame back as RGBA, waiting for the GPU to finish drawing it.
    pub fn read(&self, gpu: &Gpu) -> RgbaImage {
        read_texture(gpu, &self.texture, self.width, self.height)
    }
}

/// Reads a `width` x `height` texture of a plain 8-bit RGBA or BGRA format back as RGBA, waiting for the GPU to finish
/// drawing it. The texture needs `COPY_SRC`: an offscreen frame, or a window's frame where the window allows it
/// ([`super::WindowSurface::can_read`]).
pub fn read_texture(gpu: &Gpu, texture: &wgpu::Texture, width: u32, height: u32) -> RgbaImage {
    let unpadded = width * 4;
    let padded = unpadded.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("offscreen readback"),
        size: (padded * height) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("readback") });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
    );
    gpu.queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |result| {
        if let Err(e) = result {
            tracing::error!("reading a frame back failed: {e}");
        }
    });
    if let Err(e) = gpu.device.poll(wgpu::PollType::wait_indefinitely()) {
        tracing::error!("waiting for the GPU failed: {e}");
    }
    let mut pixels = Vec::with_capacity((unpadded * height) as usize);
    match slice.get_mapped_range() {
        Ok(mapped) => {
            for row in mapped.chunks(padded as usize) {
                pixels.extend_from_slice(&row[..unpadded as usize]);
            }
        }
        Err(e) => {
            tracing::error!("the frame read back could not be mapped: {e}");
            pixels.resize((unpadded * height) as usize, 0);
        }
    }
    buffer.unmap();
    if matches!(texture.format(), wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb) {
        for p in pixels.chunks_exact_mut(4) {
            p.swap(0, 2);
        }
    }
    RgbaImage { width, height, pixels }
}
