//! Bloom: the soft light that spreads round torches, lava, glowstone and everything else that glows (Java: `gpu.Bloom`).
//!
//! The glow buffer is shrunk step by step to half its size each time, down to a few pixels, blurring as it goes
//! (`post/bloom_down.wgsl`, the first step built with KARIS); then each step is blurred once more and added onto the
//! next bigger one on the way back up (`post/bloom_up.wgsl`). The top step ends up holding every size of blur at once,
//! from a tight halo to a wide haze. It is half the size of the screen, and the composite adds it on smoothly.
//!
//! Each step's bind group and the size of its source's texel are made when the sizes change, not per frame.

use super::GpuError;
use super::fullscreen_pass::FullscreenPass;
use super::shader::compile;
use pc_assets::Assets;
use pc_assets::shader_source::ShaderSource;

const MAX_LEVELS: usize = 7;
/// Steps stop shrinking once the smaller side would go below this many pixels.
const SMALLEST: u32 = 4;

struct Level {
    view: wgpu::TextureView,
    width: u32,
    height: u32,
}

pub struct Bloom {
    format: wgpu::TextureFormat,
    layout: wgpu::BindGroupLayout,
    first_down: wgpu::RenderPipeline,
    down: wgpu::RenderPipeline,
    up: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    stride: u64,
    levels: Vec<Level>,
    down_groups: Vec<wgpu::BindGroup>,
    up_groups: Vec<wgpu::BindGroup>,
    source: Option<(wgpu::TextureView, u32, u32)>,
}

impl Bloom {
    /// The bloom's programs, for a glow buffer of `format` (the levels have the same).
    pub fn new(device: &wgpu::Device, assets: &Assets, format: wgpu::TextureFormat) -> Result<Self, GpuError> {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bloom"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(16),
                    },
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("bloom"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let program = |file: &str, flags: &[&str]| -> Result<wgpu::ShaderModule, GpuError> {
            let label = format!("{file} {flags:?}");
            compile(device, &label, &ShaderSource::load(assets, file, flags)?)
        };
        let first_down = program("post/bloom_down.wgsl", &["KARIS"])?;
        let down = program("post/bloom_down.wgsl", &[])?;
        let up = program("post/bloom_up.wgsl", &[])?;
        let add = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        };
        let alignment = device.limits().min_uniform_buffer_offset_alignment as u64;
        Ok(Self {
            format,
            first_down: FullscreenPass::pipeline(
                device,
                "bloom down (first)",
                &first_down,
                &pipeline_layout,
                format,
                None,
            ),
            down: FullscreenPass::pipeline(device, "bloom down", &down, &pipeline_layout, format, None),
            up: FullscreenPass::pipeline(device, "bloom up", &up, &pipeline_layout, format, Some(add)),
            layout,
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("bloom"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            stride: 16u64.div_ceil(alignment) * alignment,
            levels: Vec::new(),
            down_groups: Vec::new(),
            up_groups: Vec::new(),
            source: None,
        })
    }

    /// How many steps the bloom has; the composite shares its strength out among them.
    pub fn levels(&self) -> usize {
        self.levels.len()
    }

    /// The top step, which holds the bloom once rendered.
    pub fn top(&self) -> Option<&wgpu::TextureView> {
        self.levels.first().map(|l| &l.view)
    }

    /// Makes the steps for a glow buffer of this size, if they are not made for it already.
    fn allocate(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        glow: &wgpu::TextureView,
        width: u32,
        height: u32,
    ) {
        if self.source.as_ref().is_some_and(|(view, w, h)| view == glow && *w == width && *h == height) {
            return;
        }
        self.source = Some((glow.clone(), width, height));
        self.levels.clear();
        let (mut w, mut h) = (width, height);
        while self.levels.len() < MAX_LEVELS && (w / 2).min(h / 2) >= SMALLEST {
            w /= 2;
            h /= 2;
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("bloom"),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let view = texture.create_view(&Default::default());
            self.levels.push(Level { view, width: w, height: h });
        }

        // The size of a source texel for each step: down steps first, then up steps.
        let n = self.levels.len();
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("bloom steps"),
            size: self.stride * (2 * n.max(1)) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut data = vec![0u8; params.size() as usize];
        let mut write = |step: usize, w: u32, h: u32| {
            let texel = [1.0 / w as f32, 1.0 / h as f32, 0.0, 0.0];
            let at = step * self.stride as usize;
            data[at..at + 16].copy_from_slice(bytemuck::bytes_of(&texel));
        };
        for i in 0..n {
            let (sw, sh) = if i == 0 { (width, height) } else { (self.levels[i - 1].width, self.levels[i - 1].height) };
            write(i, sw, sh);
            write(n + i, self.levels[i].width, self.levels[i].height);
        }
        queue.write_buffer(&params, 0, &data);
        let group = |source: &wgpu::TextureView, step: usize| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("bloom step"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(source) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: &params,
                            offset: step as u64 * self.stride,
                            size: wgpu::BufferSize::new(16),
                        }),
                    },
                ],
            })
        };
        self.down_groups = (0..n).map(|i| group(if i == 0 { glow } else { &self.levels[i - 1].view }, i)).collect();
        self.up_groups = (0..n).map(|i| group(&self.levels[i].view, n + i)).collect();
    }

    /// Encodes the bloom of a glow buffer of the given size, and returns the view that holds it (half the size), or
    /// `None` for a picture too small to have any.
    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        glow: &wgpu::TextureView,
        width: u32,
        height: u32,
    ) -> Option<&wgpu::TextureView> {
        self.allocate(device, queue, glow, width, height);
        if self.levels.is_empty() {
            return None;
        }
        for i in 0..self.levels.len() {
            let mut pass = FullscreenPass::begin(encoder, "bloom down", &self.levels[i].view, Some(wgpu::Color::BLACK));
            pass.set_pipeline(if i == 0 { &self.first_down } else { &self.down });
            pass.set_bind_group(0, &self.down_groups[i], &[]);
            FullscreenPass::draw(&mut pass);
        }
        for i in (1..self.levels.len()).rev() {
            let mut pass = FullscreenPass::begin(encoder, "bloom up", &self.levels[i - 1].view, None);
            pass.set_pipeline(&self.up);
            pass.set_bind_group(0, &self.up_groups[i], &[]);
            FullscreenPass::draw(&mut pass);
        }
        Some(&self.levels[0].view)
    }
}
