//! PrimeCraft's packed vertex: the one layout everything is drawn with, 32 bytes a vertex, as the
//! [`crate::tesselator::Tesselator`] writes it (Java: `gpu.VertexLayout`).
//!
//! | location | attribute | format | bytes | read in the shader as |
//! |---|---|---|---|---|
//! | 0 | position | three `f32` | 0..12 | `vec3<f32>` |
//! | 1 | texture coordinates | two `f32` | 12..20 | `vec2<f32>` |
//! | 2 | colour | four `u8`, red first | 20..24 | `vec4<f32>`, 0 to 1 (`Unorm8x4`) |
//! | 3 | normal | three `i8` and a zero | 24..28 | `vec4<f32>`, -1 to 1 (`Snorm8x4`); a zero normal means "lit from all round" |
//! | 4 | light | two `i16` | 28..32 | `vec2<i32>` (`Sint16x2`), turned to floats |
//!
//! The light is a `LightColor` split in two shorts: block light times 16, plus 256 times the glow (0 to 15), plus 4096
//! times the place in front of the face at a corner of a block's (0 to 15, so the short is negative from 8); then sky
//! light times 16 plus 256 times the ambient occlusion (0 to 4, in sixteenths). Every vertex carries every attribute.
//! Which of them a draw really gave is its `attributes` (the `HAS_` bits): the shader takes the others from the draw's
//! current colour, normal and light, as OpenGL took them from its current attributes for arrays left off.
//!
//! **Terrain** (`Program::Terrain`, for WP14) reads a second buffer, one [`SectionOffset`] per instance at location 5:
//! the corner of the section a vertex belongs to, relative to the camera, and how far the section has faded in (0 to
//! 1). A multi-draw picks each draw's offset by its first instance; vertices are relative to the section's corner.
//!
//! **Lines** (`Program::Lines`) read the vertex buffer twice, both as instance-rate buffers of stride 64: once at the
//! line's first vertex (locations 0 to 4) and once a vertex later (locations 5 to 9). Each instance is one line of a
//! line list; the vertex number, 0 to 3, picks the corner of the quad the line becomes.

use bytemuck::{Pod, Zeroable};

/// One vertex: see the module documentation.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub uv: [f32; 2],
    /// Red, green, blue and alpha, 0 to 255.
    pub color: [u8; 4],
    /// x, y and z, 127 for 1, then a zero.
    pub normal: [i8; 4],
    /// The two shorts of the light: `light & 0xFFFF`, then `light >> 16`.
    pub light: [i16; 2],
}

/// One terrain section's offset: its corner relative to the camera, and how far it has faded in.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct SectionOffset {
    pub corner: [f32; 3],
    pub fade: f32,
}

pub const STRIDE: u64 = 32;
pub const POSITION: u32 = 0;
pub const UV: u32 = 1;
pub const COLOR: u32 = 2;
pub const NORMAL: u32 = 3;
pub const LIGHT: u32 = 4;
/// In the terrain's vertex layout only: the section offset, one to a draw of a multi-draw.
pub const SECTION_OFFSET: u32 = 5;
pub const SECTION_OFFSET_STRIDE: u64 = 16;
pub const HAS_UV: u32 = 1 << UV;
pub const HAS_COLOR: u32 = 1 << COLOR;
pub const HAS_NORMAL: u32 = 1 << NORMAL;
pub const HAS_LIGHT: u32 = 1 << LIGHT;
pub const OPTIONAL: u32 = HAS_UV | HAS_COLOR | HAS_NORMAL | HAS_LIGHT;

/// The attributes of [`Vertex`] at locations 0 to 4.
pub const ATTRIBUTES: [wgpu::VertexAttribute; 5] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Unorm8x4, 3 => Snorm8x4, 4 => Sint16x2];
/// The same attributes at locations 5 to 9: the second end of a line.
pub const LINE_END_ATTRIBUTES: [wgpu::VertexAttribute; 5] =
    wgpu::vertex_attr_array![5 => Float32x3, 6 => Float32x2, 7 => Unorm8x4, 8 => Snorm8x4, 9 => Sint16x2];
pub const SECTION_OFFSET_ATTRIBUTES: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![5 => Float32x4];

/// The vertex buffer of everything but lines and terrain.
pub const CORE: [Option<wgpu::VertexBufferLayout<'static>>; 1] = [Some(wgpu::VertexBufferLayout {
    array_stride: STRIDE,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &ATTRIBUTES,
})];

/// The terrain's two buffers: vertices, and section offsets by instance.
pub const TERRAIN: [Option<wgpu::VertexBufferLayout<'static>>; 2] = [
    Some(wgpu::VertexBufferLayout {
        array_stride: STRIDE,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &ATTRIBUTES,
    }),
    Some(wgpu::VertexBufferLayout {
        array_stride: SECTION_OFFSET_STRIDE,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &SECTION_OFFSET_ATTRIBUTES,
    }),
];

/// The lines' two views of one buffer of line-list vertices, a line to an instance.
pub const LINES: [Option<wgpu::VertexBufferLayout<'static>>; 2] = [
    Some(wgpu::VertexBufferLayout {
        array_stride: STRIDE * 2,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &ATTRIBUTES,
    }),
    Some(wgpu::VertexBufferLayout {
        array_stride: STRIDE * 2,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &LINE_END_ATTRIBUTES,
    }),
];

const _: () = assert!(std::mem::size_of::<Vertex>() as u64 == STRIDE);
const _: () = assert!(std::mem::size_of::<SectionOffset>() as u64 == SECTION_OFFSET_STRIDE);
