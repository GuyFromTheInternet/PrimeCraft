//! The shell's placeholder scene: a sky with b1.7.3's day and night colours and the sun crossing it.
//!
//! It proves the chain from asset folder to screen (WGSL includes, pipeline, uniforms, presenting, reading back) and
//! shows the integrated server's clock ticking. The port of PrimeCraft's sky replaces it; delete this module then.

use crate::gpu::{Gpu, GpuError, create_shader_module};
use pc_assets::Assets;

/// What the placeholder sky shows.
#[derive(Copy, Clone, Debug)]
pub struct ShellSky {
    /// b1.7.3's `Level.getSkyColor`, without biomes or weather.
    pub zenith: [f32; 3],
    /// b1.7.3's `Dimension.getFogColor`.
    pub horizon: [f32; 3],
    /// b1.7.3's `Dimension.getTimeOfDay`: 0 at noon, 0.5 at midnight.
    pub time_of_day: f32,
}

#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    zenith: [f32; 4],
    horizon: [f32; 4],
    sun: [f32; 4],
}

pub struct ShellScene {
    pipeline: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

impl ShellScene {
    pub fn new(gpu: &Gpu, assets: &Assets, format: wgpu::TextureFormat) -> Result<Self, GpuError> {
        let module = create_shader_module(gpu, assets, "shell/sky.wgsl", &[])?;
        let layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shell sky"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let pipeline_layout = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shell sky"),
            bind_group_layouts: &[Some(&layout)],
            ..Default::default()
        });
        let pipeline = gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("shell sky"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let uniforms = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("shell sky"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shell sky"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() }],
        });
        Ok(Self { pipeline, uniforms, bind_group })
    }

    /// Draws the sky over all of `target`, which is `width` x `height` pixels.
    pub fn draw(
        &self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        width: u32,
        height: u32,
        sky: &ShellSky,
    ) {
        // The sun turns with the time of day: overhead at noon (0), under the horizon at midnight (0.5).
        let angle = sky.time_of_day * std::f32::consts::TAU;
        let aspect = width as f32 / height.max(1) as f32;
        let uniforms = Uniforms {
            zenith: [sky.zenith[0], sky.zenith[1], sky.zenith[2], 1.0],
            horizon: [sky.horizon[0], sky.horizon[1], sky.horizon[2], 1.0],
            sun: [-angle.sin() * aspect * 0.45, angle.cos() * 0.62 - 0.16, 1.0, aspect],
        };
        gpu.queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&uniforms));
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("shell sky"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.draw(0..3, 0..1);
    }
}
