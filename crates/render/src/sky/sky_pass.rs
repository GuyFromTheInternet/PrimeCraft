//! How the sky's own programs draw on wgpu (Java: what `SkyRenderer` and `StarField` did with `Shader.use`, the
//! uniform setters and `FullscreenPass.draw`).
//!
//! Each program under `shaders/sky/` reads the frame's uniforms in group 0, its own block of uniforms
//! ([`SkyUniforms`], `sky_uniforms.wgsl`) in group 1, and its pictures, if it has any, in group 2. The Java's programs
//! kept their uniforms between draws; here each draw writes a whole block into a slot of one buffer, read at a dynamic
//! offset. A slot is used once in each submission: when they run out, what was drawn with them is submitted first, as
//! [`RenderSystem::upload_frame`] does with its slots.
//!
//! The draws go into the target bound in the render system, after everything drawn so far, with its current blending,
//! colour mask, glow mask and viewport, as OpenGL drew them with its state. They do not test or write depth, so they
//! draw in passes of their own without the depth buffer. Their pipelines are made the first time a state is drawn
//! with and kept.

use crate::gpu::{BlendFunc, FrameUniforms, GpuError, RenderSystem, TargetFormats, compile_shader};
use bytemuck::{Pod, Zeroable};
use glam::Mat4;
use pc_assets::Assets;
use std::ops::Range;

/// The block of uniforms every sky program reads (`Sky` in sky_uniforms.wgsl, field for field, a 3x3 matrix taking
/// three columns of four floats).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct SkyUniforms {
    /// `uViewProjection` (the stars, the deep sky) or `uMatrix` (the sun and the moon).
    pub matrix: [f32; 16],
    /// `uInverseViewProjection` (the Milky Way, the deep sky) or `uInverseProjection` (the dome).
    pub inverse: [f32; 16],
    /// `uYear`: the stars' turn through the year.
    pub year: [[f32; 4]; 3],
    /// `uStars`: the stars' turn through the day.
    pub stars: [[f32; 4]; 3],
    /// `uDay`: the sun's turn through the day.
    pub day: [[f32; 4]; 3],
    /// `uGalactic`: directions round the camera to galactic ones.
    pub galactic: [[f32; 4]; 3],
    /// `uSky`: how dark the sky is, how much the moon pales faint things, the moon's half-width, the time.
    pub sky: [f32; 4],
    pub face: [f32; 4],
    pub glow: [f32; 4],
    pub glow_near: [f32; 4],
    pub moon: [f32; 4],
    /// x, y: `uPlace`; z: `uBloom`.
    pub place: [f32; 4],
    /// x: `uPixel`; y: `uStrength` (the Milky Way) or `uSize` (the deep sky); z: `uAnaglyph`; w: `uCover`.
    pub params: [f32; 4],
}

const _: () = assert!(std::mem::size_of::<SkyUniforms>() == 432);

impl SkyUniforms {
    pub fn new() -> Self {
        let identity = mat3(&[1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
        Self {
            matrix: Mat4::IDENTITY.to_cols_array(),
            inverse: Mat4::IDENTITY.to_cols_array(),
            year: identity,
            stars: identity,
            day: identity,
            galactic: identity,
            ..Zeroable::zeroed()
        }
    }
}

impl Default for SkyUniforms {
    fn default() -> Self {
        Self::new()
    }
}

/// A 3x3 matrix of nine floats by columns, as `setMat3` took it, laid out for WGSL.
pub fn mat3(m: &[f32; 9]) -> [[f32; 4]; 3] {
    [[m[0], m[1], m[2], 0.0], [m[3], m[4], m[5], 0.0], [m[6], m[7], m[8], 0.0]]
}

/// The sky's programs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SkyProgram {
    /// `sky/dome.wgsl`: the dome, and its cover.
    Dome,
    /// `sky/sun.wgsl`: the sun and the moon; group 2 is a [`crate::gpu::Material`].
    Sun,
    /// `sky/milky_way.wgsl`: the Milky Way's glow; group 2 is its map.
    MilkyWay,
    /// `sky/deep_sky.wgsl`: the deep sky's pictures, an instance each; group 2 is a texture array.
    DeepSky,
    /// `sky/stars.wgsl`: the stars, an instance each.
    Stars,
}

impl SkyProgram {
    const ALL: [SkyProgram; 5] = [Self::Dome, Self::Sun, Self::MilkyWay, Self::DeepSky, Self::Stars];

    fn file(self) -> &'static str {
        match self {
            Self::Dome => "sky/dome.wgsl",
            Self::Sun => "sky/sun.wgsl",
            Self::MilkyWay => "sky/milky_way.wgsl",
            Self::DeepSky => "sky/deep_sky.wgsl",
            Self::Stars => "sky/stars.wgsl",
        }
    }

    /// Generated corners make a strip of two triangles; the full-screen passes draw one triangle.
    fn topology(self) -> wgpu::PrimitiveTopology {
        match self {
            Self::Dome | Self::MilkyWay => wgpu::PrimitiveTopology::TriangleList,
            Self::Sun | Self::DeepSky | Self::Stars => wgpu::PrimitiveTopology::TriangleStrip,
        }
    }
}

/// A star: its direction (three floats), its colour and brightness, and its look (StarCatalogue's bytes).
pub const STAR_STRIDE: u64 = 20;
const STAR_ATTRIBUTES: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![
    0 => Float32x3,
    1 => Unorm8x4,
    2 => Uint8x4,
];
/// A deep sky object: four vec4s (star_field::DEEP_FLOATS floats).
pub const DEEP_STRIDE: u64 = 64;
const DEEP_ATTRIBUTES: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
    0 => Float32x4,
    1 => Float32x4,
    2 => Float32x4,
    3 => Float32x4,
];

/// What a pipeline is made for: the program, the target's colour formats, and the state OpenGL had.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Key {
    program: SkyProgram,
    color: wgpu::TextureFormat,
    glow: Option<wgpu::TextureFormat>,
    blend: Option<BlendFunc>,
    color_mask: wgpu::ColorWrites,
    glow_mask: bool,
}

/// Slots of uniforms before what was drawn with them is submitted: a frame draws a dozen, two eyes of anaglyph twice
/// as many.
const SLOTS: u64 = 64;

/// The programs, their layouts, the uniform slots and the pipelines made so far.
pub struct SkyPass {
    device: wgpu::Device,
    queue: wgpu::Queue,
    modules: Vec<wgpu::ShaderModule>,
    layouts: Vec<wgpu::PipelineLayout>,
    /// Group 2 of the Milky Way: a 2D texture and its sampler.
    pub map_layout: wgpu::BindGroupLayout,
    /// Group 2 of the deep sky: a texture array and its sampler.
    pub array_layout: wgpu::BindGroupLayout,
    frame_group: wgpu::BindGroup,
    uniform_buffer: wgpu::Buffer,
    uniform_group: wgpu::BindGroup,
    slot_size: u64,
    slot: u64,
    pipelines: Vec<(Key, wgpu::RenderPipeline)>,
}

fn texture_entry(binding: u32, dimension: wgpu::TextureViewDimension) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: dimension,
            multisampled: false,
        },
        count: None,
    }
}

fn sampler_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}

impl SkyPass {
    /// Builds the programs and their layouts; the frame's uniforms are read from the render system's buffer.
    pub fn new(rs: &mut RenderSystem, assets: &Assets) -> Result<Self, GpuError> {
        let device = rs.device.clone();
        let uniform = |binding, dynamic, size: usize| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: dynamic,
                min_binding_size: wgpu::BufferSize::new(size as u64),
            },
            count: None,
        };
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sky frame"),
            entries: &[uniform(0, false, std::mem::size_of::<FrameUniforms>())],
        });
        let sky_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sky uniforms"),
            entries: &[uniform(0, true, std::mem::size_of::<SkyUniforms>())],
        });
        let map_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("milky way map"),
            entries: &[texture_entry(0, wgpu::TextureViewDimension::D2), sampler_entry(1)],
        });
        let array_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("deep sky pictures"),
            entries: &[texture_entry(0, wgpu::TextureViewDimension::D2Array), sampler_entry(1)],
        });

        let mut modules = Vec::new();
        let mut layouts = Vec::new();
        for program in SkyProgram::ALL {
            let source = pc_assets::shader_source::ShaderSource::load(assets, program.file(), &[])?;
            modules.push(compile_shader(&device, program.file(), &source)?);
            let picture = match program {
                SkyProgram::Sun => Some(&rs.layouts.material),
                SkyProgram::MilkyWay => Some(&map_layout),
                SkyProgram::DeepSky => Some(&array_layout),
                SkyProgram::Dome | SkyProgram::Stars => None,
            };
            let groups = [Some(&frame_layout), Some(&sky_layout), picture];
            let count = if picture.is_some() { 3 } else { 2 };
            layouts.push(device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(program.file()),
                bind_group_layouts: &groups[..count],
                immediate_size: 0,
            }));
        }

        let frame_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sky frame"),
            layout: &frame_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: rs.inputs().buffer.as_entire_binding() }],
        });
        let align = device.limits().min_uniform_buffer_offset_alignment as u64;
        let slot_size = (std::mem::size_of::<SkyUniforms>() as u64).div_ceil(align) * align;
        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sky uniforms"),
            size: slot_size * SLOTS,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let uniform_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sky uniforms"),
            layout: &sky_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &uniform_buffer,
                    offset: 0,
                    size: wgpu::BufferSize::new(std::mem::size_of::<SkyUniforms>() as u64),
                }),
            }],
        });
        Ok(Self {
            queue: rs.queue.clone(),
            device,
            modules,
            layouts,
            map_layout,
            array_layout,
            frame_group,
            uniform_buffer,
            uniform_group,
            slot_size,
            slot: 0,
            pipelines: Vec::new(),
        })
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    fn pipeline(&mut self, key: Key) -> wgpu::RenderPipeline {
        if let Some((_, pipeline)) = self.pipelines.iter().find(|(k, _)| *k == key) {
            return pipeline.clone();
        }
        let index = SkyProgram::ALL.iter().position(|p| *p == key.program).expect("every program is listed");
        let module = &self.modules[index];
        let (stride, attributes): (u64, &[wgpu::VertexAttribute]) = match key.program {
            SkyProgram::Stars => (STAR_STRIDE, &STAR_ATTRIBUTES),
            SkyProgram::DeepSky => (DEEP_STRIDE, &DEEP_ATTRIBUTES),
            _ => (0, &[]),
        };
        let instances = [Some(wgpu::VertexBufferLayout {
            array_stride: stride,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes,
        })];
        let buffers = if attributes.is_empty() { &instances[..0] } else { &instances[..] };
        let blend = key.blend.map(BlendFunc::state);
        // Into the scene target (the one with a glow buffer), drawn upside down as OpenGL's window had it
        // (sky_uniforms.wgsl's glWindow; core.wgsl's toWgpuClip).
        let constants: &[(&str, f64)] = if key.glow.is_some() { &[("glWindow", 1.0)] } else { &[] };
        let compilation_options = wgpu::PipelineCompilationOptions { constants, ..Default::default() };
        let targets = [
            Some(wgpu::ColorTargetState { format: key.color, blend, write_mask: key.color_mask }),
            key.glow.map(|format| wgpu::ColorTargetState {
                format,
                blend,
                write_mask: if key.glow_mask { key.color_mask } else { wgpu::ColorWrites::empty() },
            }),
        ];
        let pipeline = self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(key.program.file()),
            layout: Some(&self.layouts[index]),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some("vs_main"),
                compilation_options: compilation_options.clone(),
                buffers,
            },
            primitive: wgpu::PrimitiveState { topology: key.program.topology(), ..Default::default() },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some("fs_main"),
                compilation_options,
                targets: &targets,
            }),
            multiview_mask: None,
            cache: None,
        });
        tracing::debug!("sky pipeline {}: {key:?}", self.pipelines.len());
        self.pipelines.push((key, pipeline.clone()));
        pipeline
    }

    /// Draws `vertices` corners (of each instance in `instances`, from `buffer`) with a program and its uniforms into
    /// the bound target, after everything drawn so far.
    pub fn draw(
        &mut self,
        rs: &mut RenderSystem,
        program: SkyProgram,
        uniforms: &SkyUniforms,
        pictures: Option<&wgpu::BindGroup>,
        vertices: u32,
        instances: Option<(&wgpu::Buffer, Range<u32>)>,
    ) {
        let Some(target) = rs.target().cloned() else {
            tracing::warn!("the sky was drawn with no target bound");
            return;
        };
        let state = rs.pipeline_state();
        let formats: TargetFormats = target.formats;
        let pipeline = self.pipeline(Key {
            program,
            color: formats.color,
            glow: formats.glow,
            blend: state.blend,
            color_mask: state.color_mask,
            glow_mask: state.glow_mask,
        });
        if self.slot == SLOTS {
            // Every slot has its uniforms for draws not yet submitted: send those first.
            rs.submit();
            self.slot = 0;
        }
        let offset = self.slot * self.slot_size;
        self.slot += 1;
        self.queue.write_buffer(&self.uniform_buffer, offset, bytemuck::bytes_of(uniforms));

        let [x, y, width, height] = rs.get_viewport();
        let (count, instance_range) = match &instances {
            Some((_, range)) => (range.len() as u64, range.clone()),
            None => (1, 0..1),
        };
        rs.profiler.draw(u64::from(vertices) * count);
        let encoder = rs.encoder();
        let glow = target.glow.as_ref().map(|view| wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(program.file()),
            color_attachments: &[
                Some(wgpu::RenderPassColorAttachment {
                    view: &target.color,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                }),
                glow,
            ],
            ..Default::default()
        });
        let width = width.min(target.width.saturating_sub(x));
        let height = height.min(target.height.saturating_sub(y));
        if width == 0 || height == 0 {
            return;
        }
        pass.set_viewport(x as f32, y as f32, width as f32, height as f32, 0.0, 1.0);
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &self.frame_group, &[]);
        pass.set_bind_group(1, &self.uniform_group, &[offset as u32]);
        if let Some(group) = pictures {
            pass.set_bind_group(2, group, &[]);
        }
        if let Some((buffer, _)) = instances {
            pass.set_vertex_buffer(0, buffer.slice(..));
        }
        pass.draw(0..vertices, instance_range);
    }
}

/// A linear sampler for the sky's pictures: repeating across (u) or clamped, clamped up and down, with mipmaps or not.
pub fn picture_sampler(device: &wgpu::Device, repeat_u: bool, mipmaps: bool) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("sky picture"),
        address_mode_u: if repeat_u { wgpu::AddressMode::Repeat } else { wgpu::AddressMode::ClampToEdge },
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        address_mode_w: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: if mipmaps { wgpu::MipmapFilterMode::Linear } else { wgpu::MipmapFilterMode::Nearest },
        ..Default::default()
    })
}
