//! Draws recorded during a frame and encoded into render passes (Java: the drawing half of `gpu.RenderSystem`, and its
//! stream buffer).
//!
//! OpenGL drew each call as it came. wgpu records commands into an encoder, inside render passes that name their
//! targets up front, and buffers are best filled in one go. So a draw is recorded: its pipeline, its uniforms (a slot in
//! one buffer, read at a dynamic offset; a draw whose uniforms are the same as the one before shares its slot), its
//! material, and where its vertices are (copied into one stream buffer, or a [`super::Mesh`]'s own). When something
//! must come after the draws so far (a copy of the scene, the bloom, the end of the frame) the list is flushed: the
//! stream and the uniforms go up with one `write_buffer` each, and the passes are encoded in order. Nothing is
//! allocated per draw once the frame's vectors have grown to fit; the stream and uniform buffers only grow.
//!
//! Draw modes are OpenGL's, as the Java passed them ([`Mode`]). Quads are drawn through the shared
//! [`super::QuadIndexBuffer`]; fans and line strips and loops become lists as they are recorded; lines are drawn by the
//! lines program, a quad each (see core.wgsl's `vs_lines`).

use super::pipelines::TargetFormats;
use super::quad_index_buffer::QuadIndexBuffer;
use super::state::DrawUniforms;
use super::vertex_layout::{self, Vertex};
use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};

/// Drawing modes, numbered as OpenGL numbers them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    Lines = 1,
    LineLoop = 2,
    LineStrip = 3,
    Triangles = 4,
    TriangleStrip = 5,
    TriangleFan = 6,
    Quads = 7,
}

impl Mode {
    /// From OpenGL's number (GL_QUADS is 7); anything else is a bug in the caller.
    pub fn from_gl(mode: i32) -> Self {
        match mode {
            1 => Self::Lines,
            2 => Self::LineLoop,
            3 => Self::LineStrip,
            4 => Self::Triangles,
            5 => Self::TriangleStrip,
            6 => Self::TriangleFan,
            7 => Self::Quads,
            _ => panic!("no drawing mode {mode}"),
        }
    }

    pub fn is_lines(self) -> bool {
        matches!(self, Self::Lines | Self::LineLoop | Self::LineStrip)
    }
}

/// How recorded vertices are drawn, once fans and line strips have become lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DrawKind {
    Triangles,
    TriangleStrip,
    /// Four vertices a quad, through the quad indices.
    Quads,
    /// Two vertices a line, a quad each through the lines program.
    Lines,
}

impl DrawKind {
    /// How a mode's vertices are drawn as they are (fans and line strips need [`expand`] first).
    pub fn of(mode: Mode) -> Self {
        match mode {
            Mode::Lines | Mode::LineLoop | Mode::LineStrip => Self::Lines,
            Mode::Triangles | Mode::TriangleFan => Self::Triangles,
            Mode::TriangleStrip => Self::TriangleStrip,
            Mode::Quads => Self::Quads,
        }
    }

    /// How many of `count` vertices make whole shapes; OpenGL drew no more.
    pub fn usable(self, count: u32) -> u32 {
        match self {
            Self::Triangles => count / 3 * 3,
            Self::TriangleStrip => {
                if count >= 3 {
                    count
                } else {
                    0
                }
            }
            Self::Quads => count / 4 * 4,
            Self::Lines => count / 2 * 2,
        }
    }
}

/// Appends a fan's triangles, or a line strip's or loop's lines, to `out`, and returns how they are drawn; `None` for
/// the modes drawn as they are (nothing appended).
pub fn expand(mode: Mode, vertices: &[Vertex], out: &mut Vec<Vertex>) -> Option<DrawKind> {
    match mode {
        Mode::TriangleFan => {
            for i in 1..vertices.len().saturating_sub(1) {
                out.extend_from_slice(&[vertices[0], vertices[i], vertices[i + 1]]);
            }
            Some(DrawKind::Triangles)
        }
        Mode::LineStrip | Mode::LineLoop => {
            for pair in vertices.windows(2) {
                out.extend_from_slice(pair);
            }
            if mode == Mode::LineLoop && vertices.len() > 1 {
                out.extend_from_slice(&[vertices[vertices.len() - 1], vertices[0]]);
            }
            Some(DrawKind::Lines)
        }
        _ => None,
    }
}

static NEXT_TARGET: AtomicU64 = AtomicU64::new(1);

/// What a pass draws into, as a framebuffer was: a colour texture, the glow beside it for the scene, and depth. Cheap
/// to clone; two targets are the same if they came from one [`RenderTarget::new`].
#[derive(Clone, Debug)]
pub struct RenderTarget {
    id: u64,
    pub color: wgpu::TextureView,
    pub glow: Option<wgpu::TextureView>,
    pub depth: Option<wgpu::TextureView>,
    pub formats: TargetFormats,
    pub width: u32,
    pub height: u32,
    /// WP16: a target of depth alone, the sun's shadow map ([`RenderTarget::depth_only`]): its passes have no colour
    /// attachment, and `color` is its depth view, never drawn into as colour.
    pub depth_only: bool,
}

impl PartialEq for RenderTarget {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl RenderTarget {
    pub fn new(
        color: (wgpu::TextureView, wgpu::TextureFormat),
        glow: Option<(wgpu::TextureView, wgpu::TextureFormat)>,
        depth: Option<(wgpu::TextureView, wgpu::TextureFormat)>,
        width: u32,
        height: u32,
    ) -> Self {
        let formats =
            TargetFormats { color: color.1, glow: glow.as_ref().map(|g| g.1), depth: depth.as_ref().map(|d| d.1) };
        Self {
            id: NEXT_TARGET.fetch_add(1, Ordering::Relaxed),
            color: color.0,
            glow: glow.map(|g| g.0),
            depth: depth.map(|d| d.0),
            formats,
            width,
            height,
            depth_only: false,
        }
    }

    /// WP16: a target of depth alone, as the sun's shadow map is (a framebuffer with no draw buffer): draws into it go
    /// through the shadow programs, which write no colour (see `RenderSystem`'s shadow pass).
    pub fn depth_only(depth: (wgpu::TextureView, wgpu::TextureFormat), width: u32, height: u32) -> Self {
        let formats = TargetFormats { color: depth.1, glow: None, depth: Some(depth.1) };
        Self {
            id: NEXT_TARGET.fetch_add(1, Ordering::Relaxed),
            color: depth.0.clone(),
            glow: None,
            depth: Some(depth.0),
            formats,
            width,
            height,
            depth_only: true,
        }
    }
}

/// How a pass starts: each attachment kept, or cleared to a value.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Loads {
    pub color: Option<wgpu::Color>,
    pub glow: Option<wgpu::Color>,
    pub depth: Option<f32>,
}

/// Where a draw's vertices are.
#[derive(Clone, Copy, Debug)]
enum Source {
    /// In the stream, from a vertex of this flush's.
    Stream { first: u32, count: u32 },
    /// In one of the flush's buffers (a mesh's).
    Buffer { buffer: u32, count: u32 },
    /// The terrain's multi-draw: vertices and section offsets, and the indirect commands.
    Terrain { vertices: u32, sections: u32, commands: u32, offset: u64, count: u32 },
    /// One terrain section, where indirect draws cannot start at another instance: its offset is bound at its place.
    TerrainSection { vertices: u32, sections: u32, section_offset: u64, base_vertex: i32, index_count: u32 },
}

#[derive(Clone, Copy, Debug)]
struct DrawRecord {
    pipeline: u32,
    uniform: u32,
    material: u32,
    viewport: [u32; 4],
    scissor: Option<[u32; 4]>,
    kind: DrawKind,
    source: Source,
}

#[derive(Debug)]
struct PassRecord {
    target: RenderTarget,
    loads: Loads,
    draws: Range<usize>,
}

/// One draw's place in the list: what [`DrawList::record`] needs besides its vertices.
#[derive(Clone, Copy, Debug)]
pub struct DrawHeader {
    pub pipeline: u32,
    pub uniform: u32,
    pub material: u32,
    pub viewport: [u32; 4],
    /// WP19: the scissor box, if one is set.
    pub scissor: Option<[u32; 4]>,
}

/// What a flush reads besides the list: the pipelines it indexes, group 0, and the quad indices.
pub struct FlushContext<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub pipelines: &'a [wgpu::RenderPipeline],
    pub frame: &'a wgpu::BindGroup,
    pub draw_layout: &'a wgpu::BindGroupLayout,
    pub quads: &'a QuadIndexBuffer,
}

/// The recorded draws of a frame, and the buffers they are uploaded into.
pub struct DrawList {
    vertices: Vec<Vertex>,
    uniforms: Vec<u8>,
    stride: u32,
    last_uniforms: Option<DrawUniforms>,
    materials: Vec<wgpu::BindGroup>,
    last_material: u64,
    buffers: Vec<wgpu::Buffer>,
    draws: Vec<DrawRecord>,
    passes: Vec<PassRecord>,
    stream: wgpu::Buffer,
    stream_used: u64,
    uniform_buffer: wgpu::Buffer,
    uniform_used: u64,
    uniform_group: Option<wgpu::BindGroup>,
}

impl DrawList {
    pub fn new(device: &wgpu::Device) -> Self {
        let alignment = device.limits().min_uniform_buffer_offset_alignment;
        let stride = (std::mem::size_of::<DrawUniforms>() as u32).div_ceil(alignment) * alignment;
        Self {
            vertices: Vec::new(),
            uniforms: Vec::new(),
            stride,
            last_uniforms: None,
            materials: Vec::new(),
            last_material: 0,
            buffers: Vec::new(),
            draws: Vec::new(),
            passes: Vec::new(),
            stream: Self::stream_buffer(device, 8 << 20),
            stream_used: 0,
            uniform_buffer: Self::uniform_buffer(device, stride as u64 * 4096),
            uniform_used: 0,
            uniform_group: None,
        }
    }

    fn stream_buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("stream"),
            size,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    fn uniform_buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("draw uniforms"),
            size,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// Starts a frame: the stream and the uniforms are written from their start again. The frame before has been
    /// submitted, and wgpu orders the new writes after its draws.
    pub fn begin_frame(&mut self) {
        self.stream_used = 0;
        self.uniform_used = 0;
    }

    /// Starts a pass into a target.
    pub fn begin_pass(&mut self, target: &RenderTarget, loads: Loads) {
        let at = self.draws.len();
        self.passes.push(PassRecord { target: target.clone(), loads, draws: at..at });
    }

    /// The pass draws are recorded into, if it is on this target.
    pub fn open_pass(&self, target: &RenderTarget) -> bool {
        self.passes.last().is_some_and(|p| p.target == *target)
    }

    /// Adds clears to the open pass if nothing has been drawn in it yet; returns whether it could.
    pub fn clear_open_pass(&mut self, loads: Loads) -> bool {
        match self.passes.last_mut() {
            Some(pass) if pass.draws.is_empty() => {
                pass.loads.color = loads.color.or(pass.loads.color);
                pass.loads.glow = loads.glow.or(pass.loads.glow);
                pass.loads.depth = loads.depth.or(pass.loads.depth);
                true
            }
            _ => false,
        }
    }

    /// A slot holding a draw's uniforms: the slot before if they are the same.
    pub fn uniforms(&mut self, uniforms: &DrawUniforms) -> u32 {
        if self.last_uniforms.as_ref() == Some(uniforms) {
            return self.uniforms.len() as u32 - self.stride;
        }
        let at = self.uniforms.len();
        self.uniforms.extend_from_slice(bytemuck::bytes_of(uniforms));
        self.uniforms.resize(at + self.stride as usize, 0);
        self.last_uniforms = Some(*uniforms);
        at as u32
    }

    /// The index of a material's bind group in this flush.
    pub fn material(&mut self, material: &super::bindings::Material) -> u32 {
        if self.last_material != material.id() || self.materials.is_empty() {
            self.materials.push(material.bind_group.clone());
            self.last_material = material.id();
        }
        self.materials.len() as u32 - 1
    }

    /// Records a draw of vertices copied into the stream. Returns how many vertices are drawn.
    pub fn record_stream(&mut self, header: DrawHeader, mode: Mode, vertices: &[Vertex]) -> (DrawKind, u32) {
        let first = self.vertices.len();
        let kind = expand(mode, vertices, &mut self.vertices).unwrap_or_else(|| {
            self.vertices.extend_from_slice(vertices);
            DrawKind::of(mode)
        });
        let count = kind.usable((self.vertices.len() - first) as u32);
        self.vertices.truncate(first + count as usize);
        if count > 0 {
            self.push(header, kind, Source::Stream { first: first as u32, count });
        }
        (kind, count)
    }

    /// Records a draw of a buffer's first `count` vertices.
    pub fn record_buffer(&mut self, header: DrawHeader, kind: DrawKind, buffer: &wgpu::Buffer, count: u32) {
        let index = self.buffer(buffer);
        self.push(header, kind, Source::Buffer { buffer: index, count });
    }

    /// Records the terrain's multi-draw: `count` indexed indirect commands from `offset` in `commands`, drawing
    /// `vertices` with one [`vertex_layout::SectionOffset`] an instance from `sections`.
    pub fn record_terrain(
        &mut self,
        header: DrawHeader,
        vertices: &wgpu::Buffer,
        sections: &wgpu::Buffer,
        commands: &wgpu::Buffer,
        offset: u64,
        count: u32,
    ) {
        let source = Source::Terrain {
            vertices: self.buffer(vertices),
            sections: self.buffer(sections),
            commands: self.buffer(commands),
            offset,
            count,
        };
        self.push(header, DrawKind::Triangles, source);
    }

    /// Records one terrain section's draw without an indirect command: `index_count` quad indices from vertex
    /// `base_vertex` of `vertices`, with the [`vertex_layout::SectionOffset`] at byte `section_offset` of `sections`.
    pub fn record_terrain_section(
        &mut self,
        header: DrawHeader,
        vertices: &wgpu::Buffer,
        sections: &wgpu::Buffer,
        section_offset: u64,
        base_vertex: i32,
        index_count: u32,
    ) {
        let source = Source::TerrainSection {
            vertices: self.buffer(vertices),
            sections: self.buffer(sections),
            section_offset,
            base_vertex,
            index_count,
        };
        self.push(header, DrawKind::Triangles, source);
    }

    fn buffer(&mut self, buffer: &wgpu::Buffer) -> u32 {
        if self.buffers.last() != Some(buffer) {
            self.buffers.push(buffer.clone());
        }
        self.buffers.len() as u32 - 1
    }

    fn push(&mut self, header: DrawHeader, kind: DrawKind, source: Source) {
        let pass = self.passes.last_mut().expect("a draw is recorded in a pass");
        self.draws.push(DrawRecord {
            pipeline: header.pipeline,
            uniform: header.uniform,
            material: header.material,
            viewport: header.viewport,
            scissor: header.scissor,
            kind,
            source,
        });
        pass.draws.end = self.draws.len();
    }

    /// Whether anything is waiting to be encoded.
    pub fn is_empty(&self) -> bool {
        self.passes.is_empty()
    }

    /// Uploads what was recorded and encodes its passes, in order; the list is empty afterwards. Returns the bytes
    /// sent to the graphics card.
    pub fn flush(&mut self, ctx: &FlushContext<'_>, encoder: &mut wgpu::CommandEncoder) -> u64 {
        if self.passes.is_empty() {
            return 0;
        }
        let stream_bytes: &[u8] = bytemuck::cast_slice(&self.vertices);
        if self.stream_used + stream_bytes.len() as u64 > self.stream.size() {
            // Draws already encoded keep the old buffer alive until they have run.
            let size = (self.stream.size() * 2).max(stream_bytes.len() as u64);
            self.stream = Self::stream_buffer(ctx.device, size);
            self.stream_used = 0;
        }
        let stream_base = self.stream_used;
        if !stream_bytes.is_empty() {
            ctx.queue.write_buffer(&self.stream, stream_base, stream_bytes);
        }
        self.stream_used += stream_bytes.len() as u64;

        if self.uniform_used + self.uniforms.len() as u64 > self.uniform_buffer.size() {
            let size = (self.uniform_buffer.size() * 2).max(self.uniforms.len() as u64);
            self.uniform_buffer = Self::uniform_buffer(ctx.device, size);
            self.uniform_used = 0;
            self.uniform_group = None;
        }
        let uniform_base = self.uniform_used as u32;
        if !self.uniforms.is_empty() {
            ctx.queue.write_buffer(&self.uniform_buffer, uniform_base as u64, &self.uniforms);
        }
        self.uniform_used += self.uniforms.len() as u64;
        let uniform_group = self.uniform_group.get_or_insert_with(|| {
            ctx.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("draw uniforms"),
                layout: ctx.draw_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &self.uniform_buffer,
                        offset: 0,
                        size: wgpu::BufferSize::new(std::mem::size_of::<DrawUniforms>() as u64),
                    }),
                }],
            })
        });

        for pass in &self.passes {
            encode_pass(
                ctx,
                encoder,
                pass,
                &self.draws,
                &self.materials,
                &self.buffers,
                &self.stream,
                stream_base,
                uniform_group,
                uniform_base,
            );
        }

        let sent = stream_bytes.len() as u64 + self.uniforms.len() as u64;
        self.vertices.clear();
        self.uniforms.clear();
        self.last_uniforms = None;
        self.materials.clear();
        self.last_material = 0;
        self.buffers.clear();
        self.draws.clear();
        self.passes.clear();
        sent
    }
}

fn load<T>(clear: Option<T>) -> wgpu::LoadOp<T> {
    clear.map_or(wgpu::LoadOp::Load, wgpu::LoadOp::Clear)
}

#[allow(clippy::too_many_arguments)]
fn encode_pass(
    ctx: &FlushContext<'_>,
    encoder: &mut wgpu::CommandEncoder,
    pass: &PassRecord,
    draws: &[DrawRecord],
    materials: &[wgpu::BindGroup],
    buffers: &[wgpu::Buffer],
    stream: &wgpu::Buffer,
    stream_base: u64,
    uniform_group: &wgpu::BindGroup,
    uniform_base: u32,
) {
    let store = wgpu::StoreOp::Store;
    let target = &pass.target;
    let color = Some(wgpu::RenderPassColorAttachment {
        view: &target.color,
        depth_slice: None,
        resolve_target: None,
        ops: wgpu::Operations { load: load(pass.loads.color), store },
    });
    let glow = target.glow.as_ref().map(|view| wgpu::RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: wgpu::Operations { load: load(pass.loads.glow), store },
    });
    let colors = if target.depth_only {
        0
    } else if target.glow.is_some() {
        2
    } else {
        1
    };
    let attachments = [color, glow];
    let colors = &attachments[..colors];
    let depth = target.depth.as_ref().map(|view| {
        let stencil = target.formats.depth.is_some_and(|f| f.has_stencil_aspect());
        wgpu::RenderPassDepthStencilAttachment {
            view,
            depth_ops: Some(wgpu::Operations { load: load(pass.loads.depth), store }),
            stencil_ops: stencil.then_some(wgpu::Operations { load: wgpu::LoadOp::Load, store }),
        }
    });
    let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("draws"),
        color_attachments: colors,
        depth_stencil_attachment: depth,
        ..Default::default()
    });
    if pass.draws.is_empty() {
        return;
    }
    rp.set_bind_group(0, ctx.frame, &[]);
    rp.set_index_buffer(ctx.quads.buffer().slice(..), wgpu::IndexFormat::Uint32);
    let mut pipeline = u32::MAX;
    let mut material = u32::MAX;
    let mut uniform = u32::MAX;
    let mut viewport = [u32::MAX; 4];
    // The shadow map's programs move depth into wgpu's range themselves; the core programs may keep OpenGL's (GL_DEPTH).
    let near = if target.depth_only { 0.0 } else { super::depth_range_near(ctx.device) };
    let mut scissor = None;
    let mut vertices: Option<(u32, u64)> = None;
    let stream_slot = u32::MAX;
    for draw in &draws[pass.draws.clone()] {
        if draw.pipeline != pipeline {
            pipeline = draw.pipeline;
            rp.set_pipeline(&ctx.pipelines[pipeline as usize]);
        }
        if draw.uniform != uniform {
            uniform = draw.uniform;
            rp.set_bind_group(1, uniform_group, &[uniform_base + uniform]);
        }
        if draw.material != material {
            material = draw.material;
            rp.set_bind_group(2, &materials[material as usize], &[]);
        }
        if draw.viewport != viewport {
            viewport = draw.viewport;
            // wgpu takes no viewport reaching past the target, which OpenGL clipped.
            let [x, y, w, h] = viewport;
            let (x, y) = (x.min(target.width - 1), y.min(target.height - 1));
            let (w, h) = (w.min(target.width - x).max(1), h.min(target.height - y).max(1));
            rp.set_viewport(x as f32, y as f32, w as f32, h as f32, near, 1.0);
        }
        if draw.scissor != scissor {
            scissor = draw.scissor;
            // wgpu takes no box reaching past the target either.
            let [x, y, w, h] = scissor.unwrap_or([0, 0, target.width, target.height]);
            let (x, y) = (x.min(target.width), y.min(target.height));
            rp.set_scissor_rect(x, y, w.min(target.width - x), h.min(target.height - y));
        }
        let stride = vertex_layout::STRIDE;
        let (buffer, slot, first, count) = match draw.source {
            Source::Stream { first, count } => (stream, stream_slot, stream_base + first as u64 * stride, count),
            Source::Buffer { buffer, count } => (&buffers[buffer as usize], buffer, 0, count),
            Source::Terrain { vertices: v, sections, commands, offset, count } => {
                rp.set_vertex_buffer(0, buffers[v as usize].slice(..));
                rp.set_vertex_buffer(1, buffers[sections as usize].slice(..));
                vertices = None;
                rp.multi_draw_indexed_indirect(&buffers[commands as usize], offset, count);
                continue;
            }
            Source::TerrainSection { vertices: v, sections, section_offset, base_vertex, index_count } => {
                rp.set_vertex_buffer(0, buffers[v as usize].slice(..));
                rp.set_vertex_buffer(1, buffers[sections as usize].slice(section_offset..));
                vertices = None;
                rp.draw_indexed(0..index_count, base_vertex, 0..1);
                continue;
            }
        };
        match draw.kind {
            DrawKind::Lines => {
                // Each line an instance; its ends are the same vertices seen from two places a vertex apart.
                rp.set_vertex_buffer(0, buffer.slice(first..first + count as u64 * stride));
                rp.set_vertex_buffer(1, buffer.slice(first + stride..first + count as u64 * stride));
                vertices = None;
                rp.draw(0..4, 0..count / 2);
            }
            kind => {
                // The stream is bound once from where this flush's vertices start; draws pick theirs by number.
                let base = if slot == stream_slot { stream_base } else { 0 };
                if vertices != Some((slot, base)) {
                    rp.set_vertex_buffer(0, buffer.slice(base..));
                    vertices = Some((slot, base));
                }
                let first_vertex = ((first - base) / stride) as u32;
                if kind == DrawKind::Quads {
                    rp.draw_indexed(0..count / 4 * 6, first_vertex as i32, 0..1);
                } else {
                    rp.draw(first_vertex..first_vertex + count, 0..1);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f32) -> Vertex {
        Vertex { position: [x, 0.0, 0.0], ..Default::default() }
    }

    #[test]
    fn fans_and_strips_become_lists() {
        let mut out = Vec::new();
        let fan: Vec<Vertex> = (0..5).map(|i| v(i as f32)).collect();
        assert_eq!(expand(Mode::TriangleFan, &fan, &mut out), Some(DrawKind::Triangles));
        let xs: Vec<f32> = out.iter().map(|v| v.position[0]).collect();
        assert_eq!(xs, [0.0, 1.0, 2.0, 0.0, 2.0, 3.0, 0.0, 3.0, 4.0]);
        out.clear();
        assert_eq!(expand(Mode::LineLoop, &fan[..3], &mut out), Some(DrawKind::Lines));
        let xs: Vec<f32> = out.iter().map(|v| v.position[0]).collect();
        assert_eq!(xs, [0.0, 1.0, 1.0, 2.0, 2.0, 0.0]);
        assert_eq!(expand(Mode::Quads, &fan, &mut out), None);
        assert_eq!(DrawKind::Quads.usable(7), 4);
        assert_eq!(Mode::from_gl(7), Mode::Quads);
    }
}
