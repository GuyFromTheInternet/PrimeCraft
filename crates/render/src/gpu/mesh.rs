//! Geometry kept on the graphics card and drawn as often as needed (Java: `gpu.Mesh`): a model's box, a section of the
//! world. It draws with whatever state is current, as a display list did: `rs.draw_mesh(&mesh)`.
//!
//! A mesh may be filled on any thread: [`Mesh::upload`] needs only the device, which wgpu lets every thread use. Each
//! upload makes a new buffer, so a draw already recorded with the old geometry still draws the old geometry, as
//! OpenGL's orphaned buffers did.

use super::draw_list::{DrawKind, Mode, expand};
use super::vertex_layout::Vertex;

#[derive(Clone, Debug, Default)]
pub struct Mesh {
    buffer: Option<wgpu::Buffer>,
    kind: Option<DrawKind>,
    count: u32,
    attributes: u32,
}

impl Mesh {
    pub fn new() -> Self {
        Self::default()
    }

    /// Replaces the mesh's geometry: vertices in [`Vertex`] layout, how to draw them, and the attributes they carry
    /// (the `HAS_` bits). Fans and line strips are turned into lists as they go up. Returns the bytes sent.
    pub fn upload(&mut self, device: &wgpu::Device, mode: Mode, vertices: &[Vertex], attributes: u32) -> u64 {
        let mut expanded = Vec::new();
        let (kind, vertices) = match expand(mode, vertices, &mut expanded) {
            Some(kind) => (kind, expanded.as_slice()),
            None => (DrawKind::of(mode), vertices),
        };
        self.kind = Some(kind);
        self.attributes = attributes;
        self.count = kind.usable(vertices.len() as u32);
        if self.count == 0 {
            self.buffer = None;
            return 0;
        }
        let bytes: &[u8] = bytemuck::cast_slice(&vertices[..self.count as usize]);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("mesh"),
            size: bytes.len() as u64,
            usage: wgpu::BufferUsages::VERTEX,
            mapped_at_creation: true,
        });
        buffer
            .slice(..)
            .get_mapped_range_mut()
            .expect("a buffer mapped at creation can be written")
            .copy_from_slice(bytes);
        buffer.unmap();
        self.buffer = Some(buffer);
        bytes.len() as u64
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// What a draw of the mesh needs: its buffer, how to draw it, how many vertices and which attributes.
    pub fn parts(&self) -> Option<(&wgpu::Buffer, DrawKind, u32, u32)> {
        Some((self.buffer.as_ref()?, self.kind?, self.count, self.attributes))
    }

    /// Frees the mesh's buffer; it can be filled again afterwards.
    pub fn delete(&mut self) {
        *self = Self::default();
    }
}
