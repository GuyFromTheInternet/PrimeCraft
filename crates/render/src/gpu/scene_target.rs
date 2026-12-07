//! The picture of the world on its way to the screen (Java: `gpu.SceneTarget`).
//!
//! The world is drawn into a target of its own with two colour buffers: the colour itself, in half floats so smooth
//! gradients keep fine steps, and the glow that light sources leave as they are drawn (core.wgsl's `fs_main`), in
//! RG11B10 floats where the device can draw into them (half floats where not); and depth with stencil. A copy of the
//! colour and the glow as they are once the sky is drawn ([`SceneTarget::copy_sky`]) is what the far edge of the world
//! fades into, and another, once the world that has settled is drawn ([`SceneTarget::copy_behind`]), what is new to the
//! view fades in over; both are bound in group 0 ([`super::bindings`]). [`SceneTarget::finish`] then blurs the glow
//! into bloom ([`super::bloom`]) and lays colour and bloom together onto the target that was bound before (the window,
//! or an offscreen frame), dithered so the gradients do not band (`post/composite.wgsl`); the interface is drawn over
//! that.

use super::bindings::neutral_texture;
use super::bloom::Bloom;
use super::draw_list::RenderTarget;
use super::fullscreen_pass::FullscreenPass;
use super::pipelines::RenderSystem;
use super::shader::compile;
use super::state::BlendFunc;
use super::{Gpu, GpuError};
use pc_assets::Assets;
use pc_assets::shader_source::ShaderSource;

/// How strongly the bloom lights up what is around a glowing thing.
const BLOOM_STRENGTH: f32 = 1.3;
pub const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth24PlusStencil8;

/// The textures of one size.
struct Textures {
    color: wgpu::Texture,
    glow: wgpu::Texture,
    sky_color: wgpu::Texture,
    sky_glow: wgpu::Texture,
    behind_color: wgpu::Texture,
    behind_glow: wgpu::Texture,
    target: RenderTarget,
    /// The composite's inputs: the colour, and the bloom (or none).
    composite_bloom: Option<wgpu::BindGroup>,
    composite_plain: wgpu::BindGroup,
}

pub struct SceneTarget {
    glow_format: wgpu::TextureFormat,
    textures: Option<Textures>,
    width: u32,
    height: u32,
    outer: Option<RenderTarget>,
    bloom: Bloom,
    composite_module: wgpu::ShaderModule,
    composite_layout: wgpu::BindGroupLayout,
    composite_pipeline_layout: wgpu::PipelineLayout,
    composite_pipelines: Vec<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    composite_params: wgpu::Buffer,
    sampler: wgpu::Sampler,
    no_bloom: wgpu::TextureView,
}

impl SceneTarget {
    pub fn new(gpu: &Gpu, assets: &Assets) -> Result<Self, GpuError> {
        let device = &gpu.device;
        let glow_format = if gpu.has(wgpu::Features::RG11B10UFLOAT_RENDERABLE) {
            wgpu::TextureFormat::Rg11b10Ufloat
        } else {
            wgpu::TextureFormat::Rgba16Float
        };
        let texture = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let composite_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("composite"),
            entries: &[
                texture(0),
                texture(1),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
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
        let composite_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("composite"),
            bind_group_layouts: &[Some(&composite_layout)],
            immediate_size: 0,
        });
        let composite_module =
            compile(device, "post/composite.wgsl", &ShaderSource::load(assets, "post/composite.wgsl", &[])?)?;
        Ok(Self {
            glow_format,
            textures: None,
            width: 0,
            height: 0,
            outer: None,
            bloom: Bloom::new(device, assets, glow_format)?,
            composite_module,
            composite_layout,
            composite_pipeline_layout,
            composite_pipelines: Vec::new(),
            composite_params: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("composite"),
                size: 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("bloom"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            no_bloom: neutral_texture(
                device,
                &gpu.queue,
                "no bloom",
                wgpu::TextureDimension::D2,
                wgpu::TextureFormat::Rgba8Unorm,
                &[0, 0, 0, 255],
            ),
        })
    }

    /// The glow buffer's format.
    pub fn glow_format(&self) -> wgpu::TextureFormat {
        self.glow_format
    }

    /// The target the world is drawn into, once [`Self::begin`] has made it.
    pub fn target(&self) -> Option<&RenderTarget> {
        self.textures.as_ref().map(|t| &t.target)
    }

    /// Starts drawing the world into this target, as big as the viewport about to be used; remembers the target bound
    /// now, which [`Self::finish`] draws the frame into.
    pub fn begin(&mut self, rs: &mut RenderSystem, width: u32, height: u32) {
        let (width, height) = (width.max(1), height.max(1));
        self.outer = rs.target().cloned();
        if self.textures.is_none() || width != self.width || height != self.height {
            self.allocate(rs, width, height);
        }
        let textures = self.textures.as_ref().expect("allocated above");
        rs.bind_target(&textures.target);
    }

    /// Keeps a copy of the picture as it is now, colour and glow, for the far edge of the world to fade into: goes
    /// right after the sky is drawn, before anything else.
    pub fn copy_sky(&self, rs: &mut RenderSystem) {
        if let Some(t) = &self.textures {
            rs.copy_texture(&t.color, &t.sky_color);
            rs.copy_texture(&t.glow, &t.sky_glow);
        }
    }

    /// Keeps a copy of the picture as it is now, colour and glow, for what fades in to fade in over: goes after the
    /// world that has settled is drawn, and before the sections of it fading in and what stands in them.
    pub fn copy_behind(&self, rs: &mut RenderSystem) {
        if let Some(t) = &self.textures {
            rs.copy_texture(&t.color, &t.behind_color);
            rs.copy_texture(&t.glow, &t.behind_glow);
        }
    }

    /// Lays the finished picture of the world, with its bloom if wanted, onto the target that was bound before, and
    /// binds that again. Leaves the drawing state as the Java's did: depth test and culling on, blending off, the
    /// colour mask open, the viewport the scene's.
    pub fn finish(&mut self, rs: &mut RenderSystem, with_bloom: bool) {
        let Some(outer) = self.outer.clone() else {
            tracing::warn!("the scene was finished with no target to lay it onto");
            return;
        };
        let Some(textures) = &self.textures else { return };
        let (width, height) = (self.width, self.height);
        let (device, queue) = (rs.device.clone(), rs.queue.clone());
        let glow_view = textures.target.glow.clone().expect("the scene has a glow buffer");
        let mut strength = 0.0;
        let mut bloom_drawn = false;
        if with_bloom {
            let encoder = rs.encoder();
            if self.bloom.render(&device, &queue, encoder, &glow_view, width, height).is_some() {
                // The bloom adds every level of blur together; share the strength out among them.
                strength = BLOOM_STRENGTH / self.bloom.levels() as f32;
                bloom_drawn = true;
            }
            rs.blend_func(BlendFunc::ALPHA);
        }
        if bloom_drawn && textures.composite_bloom.is_none() {
            let group = self.composite_group(&device, &textures.color, Some(()));
            self.textures.as_mut().expect("checked above").composite_bloom = Some(group);
        }
        let textures = self.textures.as_ref().expect("checked above");
        let group = if bloom_drawn { textures.composite_bloom.as_ref() } else { None };
        let group = group.unwrap_or(&textures.composite_plain).clone();
        queue.write_buffer(&self.composite_params, 0, bytemuck::bytes_of(&[strength, height as f32, 0.0, 0.0]));
        let format = outer.formats.color;
        let pipeline = match self.composite_pipelines.iter().find(|(f, _)| *f == format) {
            Some((_, p)) => p.clone(),
            None => {
                let p = FullscreenPass::pipeline(
                    &device,
                    "composite",
                    &self.composite_module,
                    &self.composite_pipeline_layout,
                    format,
                    None,
                );
                self.composite_pipelines.push((format, p.clone()));
                p
            }
        };
        {
            let encoder = rs.encoder();
            let mut pass = FullscreenPass::begin(encoder, "composite", &outer.color, None);
            pass.set_viewport(0.0, 0.0, width.min(outer.width) as f32, height.min(outer.height) as f32, 0.0, 1.0);
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &group, &[]);
            FullscreenPass::draw(&mut pass);
        }
        rs.bind_target(&outer);
        rs.viewport(0, 0, width, height);
        rs.disable_blend();
        rs.color_mask(true, true, true, true);
        rs.enable_depth_test();
        rs.enable_cull();
    }

    fn composite_group(&self, device: &wgpu::Device, color: &wgpu::Texture, bloom: Option<()>) -> wgpu::BindGroup {
        let color = color.create_view(&Default::default());
        let bloom_view = match (bloom, self.bloom.levels()) {
            (Some(()), n) if n > 0 => self.bloom_view(),
            _ => self.no_bloom.clone(),
        };
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("composite"),
            layout: &self.composite_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&color) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&bloom_view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                wgpu::BindGroupEntry { binding: 3, resource: self.composite_params.as_entire_binding() },
            ],
        })
    }

    fn bloom_view(&self) -> wgpu::TextureView {
        self.bloom.top().expect("the bloom has levels").clone()
    }

    fn allocate(&mut self, rs: &mut RenderSystem, width: u32, height: u32) {
        self.width = width;
        self.height = height;
        let device = rs.device.clone();
        let texture = |label, format, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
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
        let drawn = U::RENDER_ATTACHMENT | U::TEXTURE_BINDING | U::COPY_SRC;
        let copy = U::TEXTURE_BINDING | U::COPY_DST;
        let color = texture("scene colour", COLOR_FORMAT, drawn);
        let glow = texture("scene glow", self.glow_format, drawn);
        let depth = texture("scene depth", DEPTH_FORMAT, U::RENDER_ATTACHMENT);
        let sky_color = texture("scene sky", COLOR_FORMAT, copy);
        let sky_glow = texture("scene sky glow", self.glow_format, copy);
        let behind_color = texture("scene behind", COLOR_FORMAT, copy);
        let behind_glow = texture("scene behind glow", self.glow_format, copy);
        let view = |t: &wgpu::Texture| t.create_view(&Default::default());
        let target = RenderTarget::new(
            (view(&color), COLOR_FORMAT),
            Some((view(&glow), self.glow_format)),
            Some((view(&depth), DEPTH_FORMAT)),
            width,
            height,
        );
        rs.inputs().set_scene_copies(
            Some([view(&sky_color), view(&sky_glow)]),
            Some([view(&behind_color), view(&behind_glow)]),
        );
        let composite_plain = self.composite_group(&device, &color, None);
        self.textures = Some(Textures {
            color,
            glow,
            sky_color,
            sky_glow,
            behind_color,
            behind_glow,
            target,
            composite_bloom: None,
            composite_plain,
        });
    }
}
