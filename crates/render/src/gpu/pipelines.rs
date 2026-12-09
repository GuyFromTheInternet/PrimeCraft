//! The game's only way to draw (Java: `gpu.RenderSystem`), on wgpu.
//!
//! The Java class kept OpenGL's fixed pipeline as state of its own and handed it to the core shaders with each draw.
//! [`RenderSystem`] does the same, without OpenGL's state machine underneath: it derefs to the [`DrawState`] (matrix
//! stacks, colour, switches, named as the Java's), and each draw takes from it a pipeline, its uniforms and its texture,
//! recorded into the [`DrawList`] and encoded when the list is flushed.
//!
//! **Pipelines** are made the first time a [`PipelineKey`] is drawn with and kept for the rest of the game: the program
//! (core, lines or terrain), the topology, the target's formats and the [`PipelineState`] (blending, depth, culling,
//! polygon offset, colour masks). The game uses a few dozen. The key of the draw before is kept, so a run of draws in
//! one state looks nothing up.
//!
//! **Order.** Everything goes through the render system in order, as it went through the OpenGL context: draws are
//! recorded; [`RenderSystem::encoder`] flushes them and hands out the frame's command encoder for what is encoded
//! directly (copies, the bloom, the composite), which so lands after them; [`RenderSystem::submit`] ends the frame's
//! commands. A target is bound as a framebuffer was ([`RenderSystem::bind_target`]), and clearing it starts a pass that
//! clears, as `glClear` did ([`RenderSystem::clear`]).
//!
//! **The shadow pass** (WP16: `beginShadowPass`, `endShadowPass`, the `shadow` and `shadow_terrain` programs): while
//! [`DrawState::is_shadow_pass`], every draw goes through `shadow.wgsl` into the bound depth-only target (the sun's
//! shadow map, [`RenderTarget::depth_only`]), terrain through its TERRAIN build, and lines are not drawn, as the Java
//! picked its shadow programs in `drawVertexArray` and `drawTerrain`. The map drawn is a depth texture that is never
//! bound in group 0; what group 0 binds is the blurred map of moments that the compute passes make from it, so no
//! pass reads a texture it draws into (the conflict WP04 noted here does not arise).
//!
//! **Not carried over:** `forgetBindings` and `bindVertexArray`, which had no use without OpenGL objects; texture
//! units other than the material's, which are named bindings in group 0 ([`super::bindings`]).

use super::bindings::{BindLayouts, FrameInputs, Material, neutral_texture};
use super::draw_list::{DrawHeader, DrawKind, DrawList, FlushContext, Loads, Mode, RenderTarget};
use super::frame_profiler::FrameProfiler;
use super::frame_uniforms::FrameUniforms;
use super::mesh::Mesh;
use super::quad_index_buffer::QuadIndexBuffer;
use super::shader::compile;
use super::state::{BlendFunc, DrawState, PipelineState};
use super::vertex_layout::{self, Vertex};
use super::{Gpu, GpuError};
use pc_assets::Assets;
use pc_assets::shader_source::ShaderSource;
use std::collections::HashMap;

/// The formats of a target's attachments: what a pipeline drawing into it is made for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TargetFormats {
    pub color: wgpu::TextureFormat,
    /// The scene's glow beside the colour, for the bloom: drawn by `fs_main`. Without it, `fs_single`.
    pub glow: Option<wgpu::TextureFormat>,
    pub depth: Option<wgpu::TextureFormat>,
}

/// The programs on core.wgsl.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Program {
    /// Everything but lines and the terrain's multi-draw (Java: `core`).
    Core,
    /// Lines, a quad each (Java: `core_lines`, with its geometry shader).
    Lines,
    /// The world's terrain, a section an instance (Java: `terrain`, core built with TERRAIN).
    Terrain,
    /// WP16: depth only, into the sun's shadow map (Java: `shadow`, shadow.vsh and shadow.fsh).
    Shadow,
    /// WP16: the terrain into the shadow map (Java: `shadow_terrain`, shadow built with TERRAIN).
    ShadowTerrain,
}

/// How a pipeline's vertices make triangles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Topology {
    TriangleList,
    TriangleStrip,
}

/// Everything a pipeline is made from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PipelineKey {
    pub program: Program,
    pub topology: Topology,
    pub formats: TargetFormats,
    pub state: PipelineState,
}

impl PipelineKey {
    /// The program and topology a kind of draw is drawn with.
    pub fn for_kind(kind: DrawKind) -> (Program, Topology) {
        match kind {
            DrawKind::Triangles | DrawKind::Quads => (Program::Core, Topology::TriangleList),
            DrawKind::TriangleStrip => (Program::Core, Topology::TriangleStrip),
            DrawKind::Lines => (Program::Lines, Topology::TriangleStrip),
        }
    }
}

/// The pipelines made so far, each made once.
pub struct PipelineCache {
    core: wgpu::ShaderModule,
    terrain: wgpu::ShaderModule,
    shadow: wgpu::ShaderModule,
    shadow_terrain: wgpu::ShaderModule,
    layout: wgpu::PipelineLayout,
    /// Whether the core programs keep OpenGL's depth (see [`super::GL_DEPTH`]).
    gl_depth: bool,
    keys: HashMap<PipelineKey, u32>,
    pipelines: Vec<wgpu::RenderPipeline>,
}

impl PipelineCache {
    pub fn new(device: &wgpu::Device, assets: &Assets, layouts: &BindLayouts) -> Result<Self, GpuError> {
        let gl_depth = super::gl_depth(device);
        let (core_flags, terrain_flags): (&[&str], &[&str]) =
            if gl_depth { (&["GL_DEPTH"], &["TERRAIN", "GL_DEPTH"]) } else { (&[], &["TERRAIN"]) };
        let label = |flags: &[&str]| format!("core.wgsl [{}]", flags.join(" "));
        let core = compile(device, &label(core_flags), &ShaderSource::load(assets, "core.wgsl", core_flags)?)?;
        let terrain = compile(device, &label(terrain_flags), &ShaderSource::load(assets, "core.wgsl", terrain_flags)?)?;
        let shadow = compile(device, "shadow.wgsl", &ShaderSource::load(assets, "shadow.wgsl", &[])?)?;
        let shadow_terrain =
            compile(device, "shadow.wgsl [TERRAIN]", &ShaderSource::load(assets, "shadow.wgsl", &["TERRAIN"])?)?;
        Ok(Self {
            core,
            terrain,
            shadow,
            shadow_terrain,
            layout: layouts.pipeline.clone(),
            gl_depth,
            keys: HashMap::new(),
            pipelines: Vec::new(),
        })
    }

    /// The pipeline for a key, made now if it is new; an index into [`Self::pipelines`].
    pub fn get(&mut self, device: &wgpu::Device, key: &PipelineKey) -> u32 {
        if let Some(&index) = self.keys.get(key) {
            return index;
        }
        let pipeline = self.create(device, key);
        let index = self.pipelines.len() as u32;
        self.pipelines.push(pipeline);
        self.keys.insert(*key, index);
        tracing::debug!("pipeline {index}: {key:?}");
        index
    }

    pub fn pipelines(&self) -> &[wgpu::RenderPipeline] {
        &self.pipelines
    }

    fn create(&self, device: &wgpu::Device, key: &PipelineKey) -> wgpu::RenderPipeline {
        let (module, entry, buffers): (_, _, &[Option<wgpu::VertexBufferLayout<'_>>]) = match key.program {
            Program::Core => (&self.core, "vs_main", &vertex_layout::CORE),
            Program::Lines => (&self.core, "vs_lines", &vertex_layout::LINES),
            Program::Terrain => (&self.terrain, "vs_main", &vertex_layout::TERRAIN),
            Program::Shadow => (&self.shadow, "vs_shadow", &vertex_layout::CORE),
            Program::ShadowTerrain => (&self.shadow_terrain, "vs_shadow", &vertex_layout::TERRAIN),
        };
        let shadow = matches!(key.program, Program::Shadow | Program::ShadowTerrain);
        // Into the scene target (the one with a glow buffer), drawn upside down as OpenGL's window had it, rows from the
        // bottom (core.wgsl's toWgpuClip), so that the GPU rounds what it interpolates as it did for the Java. Its
        // triangles then turn the other way round on the screen, so their front is clockwise.
        let scene = !shadow && key.formats.glow.is_some();
        let constants: &[(&str, f64)] = if scene { &[("glWindow", 1.0)] } else { &[] };
        let compilation_options = wgpu::PipelineCompilationOptions { constants, ..Default::default() };
        let state = &key.state;
        let blend = state.blend.map(BlendFunc::state);
        let targets = [
            Some(wgpu::ColorTargetState { format: key.formats.color, blend, write_mask: state.color_mask }),
            key.formats.glow.map(|format| wgpu::ColorTargetState {
                format,
                blend,
                write_mask: if state.glow_mask { state.color_mask } else { wgpu::ColorWrites::empty() },
            }),
        ];
        let (fragment, targets) = if shadow {
            // Depth alone: the fragment stage only drops what casts no shadow.
            ("fs_shadow", &targets[..0])
        } else if key.formats.glow.is_some() {
            ("fs_main", &targets[..])
        } else {
            ("fs_single", &targets[..1])
        };
        let depth_stencil = key.formats.depth.map(|format| wgpu::DepthStencilState {
            format,
            depth_write_enabled: Some(state.depth_write),
            depth_compare: Some(state.depth_test.unwrap_or(wgpu::CompareFunction::Always)),
            stencil: wgpu::StencilState::default(),
            bias: match state.polygon_offset {
                Some((factor, units)) => {
                    wgpu::DepthBiasState { constant: units, slope_scale: f32::from_bits(factor), clamp: 0.0 }
                }
                None => wgpu::DepthBiasState::default(),
            },
        });
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("core"),
            layout: Some(&self.layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some(entry),
                compilation_options: compilation_options.clone(),
                buffers,
            },
            primitive: wgpu::PrimitiveState {
                topology: match key.topology {
                    Topology::TriangleList => wgpu::PrimitiveTopology::TriangleList,
                    Topology::TriangleStrip => wgpu::PrimitiveTopology::TriangleStrip,
                },
                front_face: if scene { wgpu::FrontFace::Cw } else { wgpu::FrontFace::Ccw },
                cull_mode: state.cull.then_some(wgpu::Face::Back),
                // OpenGL's depth: clamped, not clipped at z = 0; the clip distances clip instead (GL_DEPTH).
                unclipped_depth: self.gl_depth && !shadow,
                ..Default::default()
            },
            depth_stencil,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState { module, entry_point: Some(fragment), compilation_options, targets }),
            multiview_mask: None,
            cache: None,
        })
    }
}

/// The frame uniforms are copied into their buffer in order with the draws, from slots of this staging buffer, so
/// that draws before an upload see the old values (the two eyes of anaglyph draw the world twice in a frame).
const FRAME_SLOTS: u64 = 16;

/// The render system: see the module documentation.
pub struct RenderSystem {
    state: DrawState,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub layouts: BindLayouts,
    /// The frame's uniforms: fill them in, then [`RenderSystem::upload_frame`].
    pub frame: FrameUniforms,
    pub profiler: FrameProfiler,
    inputs: FrameInputs,
    frame_staging: wgpu::Buffer,
    frame_slot: u64,
    cache: PipelineCache,
    list: DrawList,
    quads: QuadIndexBuffer,
    material: Material,
    white: Material,
    full_emission: wgpu::TextureView,
    target: Option<RenderTarget>,
    clear_color: [f32; 4],
    encoder: Option<wgpu::CommandEncoder>,
    last_key: Option<(PipelineKey, u32)>,
}

impl std::ops::Deref for RenderSystem {
    type Target = DrawState;
    fn deref(&self) -> &DrawState {
        &self.state
    }
}

impl std::ops::DerefMut for RenderSystem {
    fn deref_mut(&mut self) -> &mut DrawState {
        &mut self.state
    }
}

impl RenderSystem {
    /// Builds the shaders, layouts and buffers; once, when the device is made (Java: `RenderSystem.init`).
    pub fn new(gpu: &Gpu, assets: &Assets) -> Result<Self, GpuError> {
        let device = &gpu.device;
        let layouts = BindLayouts::new(device);
        let cache = PipelineCache::new(device, assets, &layouts)?;
        let full_emission = neutral_texture(
            device,
            &gpu.queue,
            "full emission",
            wgpu::TextureDimension::D2,
            wgpu::TextureFormat::R8Unorm,
            &[255],
        );
        let white_texture = neutral_texture(
            device,
            &gpu.queue,
            "white",
            wgpu::TextureDimension::D2,
            wgpu::TextureFormat::Rgba8Unorm,
            &[255; 4],
        );
        let sampler = super::bindings::texture_sampler(device, false, false, None);
        let white = Material::new(device, &layouts.material, "white", &white_texture, &full_emission, &sampler, 1);
        let frame_size = std::mem::size_of::<FrameUniforms>() as u64;
        let frame_staging = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame uniforms staging"),
            size: frame_size * FRAME_SLOTS,
            usage: wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let inputs = FrameInputs::new(device, &gpu.queue);
        let frame = FrameUniforms::new();
        gpu.queue.write_buffer(&inputs.buffer, 0, bytemuck::bytes_of(&frame));
        Ok(Self {
            state: DrawState::new(),
            device: device.clone(),
            queue: gpu.queue.clone(),
            profiler: FrameProfiler::new(gpu),
            frame,
            inputs,
            frame_staging,
            frame_slot: 0,
            cache,
            list: DrawList::new(device),
            quads: QuadIndexBuffer::new(device),
            material: white.clone(),
            white,
            full_emission,
            layouts,
            target: None,
            clear_color: [0.0; 4],
            encoder: None,
            last_key: None,
        })
    }

    /// One texel of full emission, the emission map of textures that have none of their own.
    pub fn full_emission(&self) -> &wgpu::TextureView {
        &self.full_emission
    }

    /// A white texture: what is drawn with nothing bound.
    pub fn white(&self) -> &Material {
        &self.white
    }

    /// The draw state alone, for code that takes it apart from the rest.
    pub fn state(&mut self) -> &mut DrawState {
        &mut self.state
    }

    // ------------------------------------------------------------------------------------------------ frames

    /// Starts a frame: submits anything left of the one before, and starts writing the stream and the uniforms from
    /// their start again.
    pub fn begin_frame(&mut self) {
        self.submit();
        self.list.begin_frame();
        self.frame_slot = 0;
        self.profiler.begin_frame();
    }

    /// Sends [`Self::frame`] to the graphics card; draws from now on see it, draws before keep what they saw.
    pub fn upload_frame(&mut self) {
        if self.frame_slot == FRAME_SLOTS {
            // More uploads than slots in a frame: start over after sending what was drawn with them.
            self.submit();
            self.frame_slot = 0;
        }
        let size = std::mem::size_of::<FrameUniforms>() as u64;
        let at = self.frame_slot * size;
        self.frame_slot += 1;
        self.queue.write_buffer(&self.frame_staging, at, bytemuck::bytes_of(&self.frame));
        self.flush();
        let encoder = encoder_of(&mut self.encoder, &self.device);
        encoder.copy_buffer_to_buffer(&self.frame_staging, at, &self.inputs.buffer, 0, size);
    }

    /// The frame's inputs in group 0, to change (WP16's light volume and shadow map, the scene's copies). What was
    /// drawn before is flushed first, so it keeps the inputs it was drawn with.
    pub fn inputs(&mut self) -> &mut FrameInputs {
        self.flush();
        &mut self.inputs
    }

    /// The frame's command encoder, after everything drawn so far: for encoding passes and copies of one's own, which
    /// then come after those draws.
    pub fn encoder(&mut self) -> &mut wgpu::CommandEncoder {
        self.flush();
        encoder_of(&mut self.encoder, &self.device)
    }

    /// Encodes everything drawn so far.
    pub fn flush(&mut self) {
        if self.list.is_empty() {
            return;
        }
        let encoder = encoder_of(&mut self.encoder, &self.device);
        let ctx = FlushContext {
            device: &self.device,
            queue: &self.queue,
            pipelines: self.cache.pipelines(),
            frame: self.inputs.bind_group(&self.device, &self.layouts),
            draw_layout: &self.layouts.draw,
            quads: &self.quads,
        };
        let sent = self.list.flush(&ctx, encoder);
        self.profiler.upload(sent);
    }

    /// Flushes and submits the commands so far, if there are any; the next draw starts a new encoder.
    pub fn submit(&mut self) -> Option<wgpu::SubmissionIndex> {
        self.flush();
        let encoder = self.encoder.take()?;
        self.queue.submit([encoder.finish()])
    }

    /// Ends the frame: submits its commands and files the profiler's record of it.
    pub fn end_frame(&mut self) -> Option<wgpu::SubmissionIndex> {
        if self.profiler.gpu_enabled() {
            self.flush();
            self.profiler.resolve_queries(encoder_of(&mut self.encoder, &self.device));
        }
        let index = self.submit();
        self.profiler.end_frame();
        index
    }

    /// Waits for the graphics card to finish everything submitted, for the profiler's sync mode.
    fn sync(&mut self) {
        if self.profiler.sync() {
            self.submit();
            if let Err(e) = self.device.poll(wgpu::PollType::wait_indefinitely()) {
                tracing::error!("waiting for the GPU failed: {e}");
            }
        }
    }

    /// Copies a whole texture into another of the same size and format, after what was drawn so far.
    pub fn copy_texture(&mut self, from: &wgpu::Texture, to: &wgpu::Texture) {
        let size = from.size();
        self.encoder().copy_texture_to_texture(from.as_image_copy(), to.as_image_copy(), size);
    }

    /// Begins a section of the frame for the profiler: timed on this thread, and on the graphics card between the
    /// draws before it and after it.
    pub fn begin_section(&mut self, section: usize) {
        self.sync();
        if self.profiler.gpu_enabled() {
            self.flush();
            self.profiler.begin(section, Some(encoder_of(&mut self.encoder, &self.device)));
        } else {
            self.profiler.begin(section, None);
        }
    }

    pub fn end_section(&mut self, section: usize) {
        self.sync();
        if self.profiler.gpu_enabled() {
            self.flush();
            self.profiler.end(section, Some(encoder_of(&mut self.encoder, &self.device)));
        } else {
            self.profiler.end(section, None);
        }
    }

    // ------------------------------------------------------------------------------------------------ targets

    /// Draws from now on go into this target, as binding a framebuffer did.
    pub fn bind_target(&mut self, target: &RenderTarget) {
        if self.target.as_ref() != Some(target) {
            self.target = Some(target.clone());
        }
    }

    pub fn target(&self) -> Option<&RenderTarget> {
        self.target.as_ref()
    }

    pub fn clear_color(&mut self, r: f32, g: f32, b: f32, a: f32) {
        self.clear_color = [r, g, b, a];
    }

    /// Clears the bound target's colour (both colour buffers of the scene, as OpenGL cleared every draw buffer) and
    /// depth, as far as the colour and depth masks let it (a colour mask clears all or nothing here).
    pub fn clear(&mut self, color: bool, depth: bool) {
        let [r, g, b, a] = self.clear_color.map(f64::from);
        let value = wgpu::Color { r, g, b, a };
        let color = color && !self.state.pipeline_state().color_mask.is_empty();
        let depth = depth && self.state.pipeline_state().depth_write;
        let glow = color && self.state.pipeline_state().glow_mask;
        self.clear_loads(Loads {
            color: color.then_some(value),
            glow: glow.then_some(value),
            depth: depth.then_some(1.0),
        });
    }

    /// `glClear` with OpenGL's mask: 0x4000 colour, 0x100 depth.
    pub fn clear_gl(&mut self, mask: i32) {
        self.clear(mask & 0x4000 != 0, mask & 0x100 != 0);
    }

    /// Clears the scene's glow buffer to no glow (Java: `SceneTarget.clearGlow`).
    pub fn clear_glow(&mut self) {
        self.clear_loads(Loads { glow: Some(wgpu::Color::TRANSPARENT), ..Default::default() });
    }

    fn clear_loads(&mut self, mut loads: Loads) {
        let Some(target) = &self.target else { return };
        if target.depth_only {
            loads.color = None;
        }
        if target.glow.is_none() {
            loads.glow = None;
        }
        if target.depth.is_none() {
            loads.depth = None;
        }
        if loads == Loads::default() {
            return;
        }
        if !(self.list.open_pass(target) && self.list.clear_open_pass(loads)) {
            self.list.begin_pass(target, loads);
        }
    }

    // ------------------------------------------------------------------------------------------------ textures

    /// Binds a texture (its material) for drawing, as `bindTexture` did; its emission map comes with it.
    pub fn bind_texture(&mut self, material: &Material) {
        if self.material != *material {
            self.material = material.clone();
        }
    }

    pub fn bound_texture(&self) -> &Material {
        &self.material
    }

    // ------------------------------------------------------------------------------------------------ drawing

    fn header(&mut self, kind: DrawKind, program: Option<Program>, attributes: u32) -> Option<DrawHeader> {
        let (kind_program, topology) = PipelineKey::for_kind(kind);
        let mut program = program.unwrap_or(kind_program);
        if self.state.is_shadow_pass() {
            // WP16: everything casts its shadow through the shadow programs, except lines, which cast none.
            program = match program {
                Program::Lines => return None,
                Program::Terrain | Program::ShadowTerrain => Program::ShadowTerrain,
                _ => Program::Shadow,
            };
        }
        let Some(target) = &self.target else {
            tracing::warn!("a draw with no target bound");
            return None;
        };
        if !self.list.open_pass(target) {
            self.list.begin_pass(target, Loads::default());
        }
        let key = PipelineKey { program, topology, formats: target.formats, state: self.state.pipeline_state() };
        let pipeline = match self.last_key {
            Some((last, index)) if last == key => index,
            _ => {
                let index = self.cache.get(&self.device, &key);
                self.last_key = Some((key, index));
                index
            }
        };
        let uniforms = self.state.uniforms(attributes & vertex_layout::OPTIONAL);
        Some(DrawHeader {
            pipeline,
            uniform: self.list.uniforms(&uniforms),
            material: self.list.material(&self.material),
            viewport: self.state.get_viewport(),
            scissor: self.state.get_scissor(),
        })
    }

    /// Draws vertices with the current state, streaming them to the graphics card: the Tesselator's way of drawing.
    /// `attributes` are the `HAS_` bits of what the vertices carry; the rest come from the current values.
    pub fn draw(&mut self, mode: Mode, vertices: &[Vertex], attributes: u32) {
        if vertices.is_empty() {
            return;
        }
        let kind = DrawKind::of(mode);
        let Some(header) = self.header(kind, None, attributes) else { return };
        let (kind, count) = self.list.record_stream(header, mode, vertices);
        if kind == DrawKind::Quads {
            self.quads.ensure(&self.device, count / 4);
        }
        self.profiler.draw(count as u64);
    }

    /// Draws a mesh with the current state.
    pub fn draw_mesh(&mut self, mesh: &Mesh) {
        let Some((buffer, kind, count, attributes)) = mesh.parts() else { return };
        let Some(header) = self.header(kind, None, attributes) else { return };
        if kind == DrawKind::Quads {
            self.quads.ensure(&self.device, count / 4);
        }
        self.list.record_buffer(header, kind, buffer, count);
        self.profiler.draw(count as u64);
    }

    /// Draws sections of the world's terrain at once with the current state (Java: `drawTerrain`): `count` indexed
    /// indirect commands of five words each (index count, 1, first index 0, base vertex, base instance) from `offset`
    /// in `commands`, through the quad indices; the base instance picks each draw's [`vertex_layout::SectionOffset`]
    /// in `sections`. Needs `INDIRECT_FIRST_INSTANCE` for base instances other than 0. `vertex_count` is for the
    /// profiler, and `max_quads` the most quads one command draws.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_terrain(
        &mut self,
        vertices: &wgpu::Buffer,
        sections: &wgpu::Buffer,
        commands: &wgpu::Buffer,
        offset: u64,
        count: u32,
        vertex_count: u64,
        max_quads: u32,
    ) {
        if count == 0 {
            return;
        }
        let Some(header) = self.header(DrawKind::Triangles, Some(Program::Terrain), vertex_layout::OPTIONAL) else {
            return;
        };
        self.quads.ensure(&self.device, max_quads);
        self.list.record_terrain(header, vertices, sections, commands, offset, count);
        self.profiler.draws(1, vertex_count);
    }

    /// Draws one section of the terrain (`vertex_count` vertices from `first_vertex`, quads) with the
    /// [`vertex_layout::SectionOffset`] at byte `section_offset` of `sections`: what [`RenderSystem::draw_terrain`]
    /// does a command at a time, on a device without `INDIRECT_FIRST_INSTANCE`.
    pub fn draw_terrain_section(
        &mut self,
        vertices: &wgpu::Buffer,
        sections: &wgpu::Buffer,
        section_offset: u64,
        first_vertex: u32,
        vertex_count: u32,
    ) {
        if vertex_count < 4 {
            return;
        }
        let Some(header) = self.header(DrawKind::Triangles, Some(Program::Terrain), vertex_layout::OPTIONAL) else {
            return;
        };
        self.quads.ensure(&self.device, vertex_count / 4);
        let index_count = vertex_count / 4 * 6;
        self.list.record_terrain_section(header, vertices, sections, section_offset, first_vertex as i32, index_count);
        self.profiler.draws(1, vertex_count as u64);
    }
}

/// The frame's encoder, made if there is none yet.
fn encoder_of<'a>(slot: &'a mut Option<wgpu::CommandEncoder>, device: &wgpu::Device) -> &'a mut wgpu::CommandEncoder {
    slot.get_or_insert_with(|| device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame") }))
}
