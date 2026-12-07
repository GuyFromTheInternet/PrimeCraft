//! Shapes whose corners the vertex shader makes from the vertex number alone, so they need no vertex buffer (Java:
//! `gpu.FullscreenPass`): one triangle over the whole viewport for passes that work on every pixel (`fullscreen.wgsl`:
//! the sky's dome, the bloom, putting the frame together), or a square for the sun and the moon. wgpu needs no empty
//! vertex array to draw with, so what is left is the draw and the pipeline such passes are made of.

/// Draws generated shapes; see the module documentation.
pub struct FullscreenPass;

impl FullscreenPass {
    /// Draws one triangle over the whole viewport with the pipeline set.
    pub fn draw(pass: &mut wgpu::RenderPass<'_>) {
        Self::draw_generated(pass, 3);
    }

    /// Draws `count` vertices that the pipeline set makes itself.
    pub fn draw_generated(pass: &mut wgpu::RenderPass<'_>, count: u32) {
        pass.draw(0..count, 0..1);
    }

    /// A pipeline for a program of `vs_main` and `fs_main` drawing into one colour target, with no depth: what every
    /// post-processing pass is.
    pub fn pipeline(
        device: &wgpu::Device,
        label: &str,
        module: &wgpu::ShaderModule,
        layout: &wgpu::PipelineLayout,
        format: wgpu::TextureFormat,
        blend: Option<wgpu::BlendState>,
    ) -> wgpu::RenderPipeline {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        })
    }

    /// A pass into one colour target, cleared or kept.
    pub fn begin<'e>(
        encoder: &'e mut wgpu::CommandEncoder,
        label: &str,
        target: &wgpu::TextureView,
        clear: Option<wgpu::Color>,
    ) -> wgpu::RenderPass<'e> {
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(label),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: clear.map_or(wgpu::LoadOp::Load, wgpu::LoadOp::Clear),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        })
    }
}
