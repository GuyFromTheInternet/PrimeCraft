//! `client.renderer.terrain.QuadSlicer`: sorts the quads of a section's solid layer into groups by the way they face,
//! so that a pass can leave out whole groups that cannot show in it, a range of the layer each, instead of having the
//! graphics card throw them away one triangle at a time.
//!
//! A quad faces one of the six ways along the axes when its corners lie exactly on a plane across that axis and both
//! its triangles plainly face the same way along it (worked out from their corners, as the graphics card works out
//! which side of a triangle it sees); any other quad faces no one way, and is always drawn. The groups:
//! - [`NO_SHADOW`]: quads lit from all round (plants, torches, fire: their normals are nought), which cast no shadow;
//! - for each of the six ways, the faces of solid blocks (whole opaque cubes) and apart from them those of anything
//!   else;
//! - [`UNALIGNED`]: quads that face no one way.
//!
//! The world's pass leaves out the six ways' groups that face away from the camera all through the section. The
//! shadow map's leaves out what faces along the light's way, the solid blocks' faces turned away from the light, and
//! what casts no shadow. The groups lie in an order that keeps each pass's few ranges together (see the constants).
//! Within a group the quads keep the order they were built in, which decides between two in the same place (the
//! grass side's tint over the grass side).

use super::section_mesh::SectionMesh;
use crate::gpu::vertex_layout::Vertex;

// The six ways along the axes, and none.
pub const POS_X: usize = 0;
pub const NEG_X: usize = 1;
pub const POS_Y: usize = 2;
pub const NEG_Y: usize = 3;
pub const POS_Z: usize = 4;
pub const NEG_Z: usize = 5;
pub const NO_FACING: usize = 6;

// The groups, in the order they lie in.
pub const NO_SHADOW: usize = 0;
pub const SOLID_POS_X: usize = 1;
pub const OTHER_POS_X: usize = 2;
pub const OTHER_NEG_X: usize = 3;
pub const SOLID_NEG_X: usize = 4;
pub const SOLID_NEG_Y: usize = 5;
pub const OTHER_NEG_Y: usize = 6;
pub const OTHER_POS_Y: usize = 7;
pub const SOLID_POS_Y: usize = 8;
pub const UNALIGNED: usize = 9;
pub const SOLID_POS_Z: usize = 10;
pub const OTHER_POS_Z: usize = 11;
pub const OTHER_NEG_Z: usize = 12;
pub const SOLID_NEG_Z: usize = 13;
pub const SLOTS: usize = 14;
/// Every group.
pub const ALL: u32 = (1 << SLOTS) - 1;

/// The group of a solid block's faces, and of anything else's, for each of the six ways.
pub const SOLID_SLOT: [usize; 6] = [SOLID_POS_X, SOLID_NEG_X, SOLID_POS_Y, SOLID_NEG_Y, SOLID_POS_Z, SOLID_NEG_Z];
pub const OTHER_SLOT: [usize; 6] = [OTHER_POS_X, OTHER_NEG_X, OTHER_POS_Y, OTHER_NEG_Y, OTHER_POS_Z, OTHER_NEG_Z];
/// Each way's unit normal.
pub const NORMAL: [[i32; 3]; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];

/// Where each group starts, in quads, the last entry where the last ends.
pub type Slots = [u32; SLOTS + 1];

/// The slicer's scratch. One is used by one thread at a time.
#[derive(Default)]
pub struct QuadSlicer {
    scratch: Vec<Vertex>,
    slot_of: Vec<u8>,
}

impl QuadSlicer {
    pub fn new() -> Self {
        Self::default()
    }

    /// `slice`: sorts the solid layer of a mesh into groups in place, if it has one, setting the mesh's
    /// [`SectionMesh::slots`] and [`SectionMesh::bounds`]; which of its quads are solid blocks' faces the mesh's
    /// [`SectionMesh::solid`] says.
    pub fn slice(&mut self, mesh: &mut SectionMesh) {
        let layer = &mut mesh.layers[0];
        if layer.is_empty() || !layer.len().is_multiple_of(4) {
            return;
        }
        let quads = layer.len() / 4;
        let mut slots = [0u32; SLOTS + 1];
        let mut bounds = empty_bounds();
        self.slot_of.clear();
        // Each quad's group, counted; the counts become where each group starts.
        let mut count = [0u32; SLOTS];
        for q in 0..quads {
            let quad = &layer[q * 4..q * 4 + 4];
            let slot = slot_of(quad, mesh.solid.get(q).copied().unwrap_or(false));
            self.slot_of.push(slot as u8);
            count[slot] += 1;
            let facing = facing_of_slot(slot);
            if facing != NO_FACING {
                bound(&mut bounds, facing, quad);
            }
        }
        for s in 0..SLOTS {
            slots[s + 1] = slots[s] + count[s];
        }

        // Each quad to the next place of its group: in the order built within each.
        self.scratch.clear();
        self.scratch.extend_from_slice(layer);
        let mut next = [0u32; SLOTS];
        next.copy_from_slice(&slots[..SLOTS]);
        for q in 0..quads {
            let slot = self.slot_of[q] as usize;
            let to = next[slot] as usize;
            next[slot] += 1;
            layer[to * 4..to * 4 + 4].copy_from_slice(&self.scratch[q * 4..q * 4 + 4]);
        }
        mesh.slots = Some(slots);
        mesh.bounds = bounds;
    }
}

/// Bounds for no quads at all: no way's group can be seen.
pub fn empty_bounds() -> [f32; 6] {
    std::array::from_fn(|f| if (f & 1) == 0 { f32::INFINITY } else { f32::NEG_INFINITY })
}

/// Takes a quad facing one of the six ways into that way's bound: its plane's place along the way's axis.
fn bound(bounds: &mut [f32; 6], facing: usize, quad: &[Vertex]) {
    let plane = quad[0].position[facing >> 1];
    if (facing & 1) == 0 {
        bounds[facing] = java_min(bounds[facing], plane);
    } else {
        bounds[facing] = java_max(bounds[facing], plane);
    }
}

/// Java's `Math.min` on floats: NaN wins, and -0 is less than 0.
fn java_min(a: f32, b: f32) -> f32 {
    if a.is_nan() {
        a
    } else if a == 0.0 && b == 0.0 && b.is_sign_negative() {
        b
    } else if a <= b {
        a
    } else {
        b
    }
}

/// Java's `Math.max` on floats: NaN wins, and 0 is more than -0.
fn java_max(a: f32, b: f32) -> f32 {
    if a.is_nan() {
        a
    } else if a == 0.0 && b == 0.0 && a.is_sign_negative() {
        b
    } else if a >= b {
        a
    } else {
        b
    }
}

/// The way a group's quads face, or [`NO_FACING`].
pub fn facing_of_slot(slot: usize) -> usize {
    (0..6).find(|&f| SOLID_SLOT[f] == slot || OTHER_SLOT[f] == slot).unwrap_or(NO_FACING)
}

/// The group of a quad, solid if a solid block built it.
pub fn slot_of(quad: &[Vertex], solid: bool) -> usize {
    if casts_no_shadow(quad) {
        return NO_SHADOW;
    }
    let facing = facing(quad);
    if facing == NO_FACING {
        UNALIGNED
    } else if solid {
        SOLID_SLOT[facing]
    } else {
        OTHER_SLOT[facing]
    }
}

/// Whether all four corners of a quad have the nought normal that the shadow pass keeps out of the shadow map.
pub fn casts_no_shadow(quad: &[Vertex]) -> bool {
    quad.iter().all(|v| {
        // As the graphics card reads a signed normalised byte, and as the shadow shader tests it.
        let n = |b: i8| (b as f32 / 127.0).max(-1.0);
        let (x, y, z) = (n(v.normal[0]), n(v.normal[1]), n(v.normal[2]));
        x * x + y * y + z * z < 0.25
    })
}

/// `facing`: the way a quad faces. One of the six when all four corners lie exactly on one plane across an axis (the
/// same float along it) and both its triangles (corners 0 1 2 and 2 3 0, as the quad index buffer draws them) plainly
/// face the same way along it, or one of them has two corners in the same place and so no area; [`NO_FACING`] for
/// anything else, which is then always drawn.
pub fn facing(quad: &[Vertex]) -> usize {
    let c: [[f32; 3]; 4] = std::array::from_fn(|v| quad[v].position);
    for axis in 0..3 {
        if c[0][axis] != c[1][axis] || c[0][axis] != c[2][axis] || c[0][axis] != c[3][axis] {
            continue;
        }
        // Across the axis, in the order that makes the normal along it come out positive for counter-clockwise
        // corners: y z across x, z x across y, x y across z.
        let u = (axis + 1) % 3;
        let w = (axis + 2) % 3;
        let first = side(&c, 0, 1, 2, u, w);
        let second = side(&c, 2, 3, 0, u, w);
        if first == UNCLEAR || second == UNCLEAR || first == 0 && second == 0 {
            return NO_FACING;
        }
        let sign = if first != 0 { first } else { second };
        if second != 0 && second != sign {
            return NO_FACING;
        }
        return axis * 2 + if sign > 0 { 0 } else { 1 };
    }
    NO_FACING
}

const UNCLEAR: i32 = 2;

/// Which way a triangle faces across the plane of u and w: 1 or -1; 0 when two of its corners are in the same place;
/// [`UNCLEAR`] when it is so thin that rounding could turn it either way. In doubles, in which the floats' differences
/// and their products are exact for anything a block is made of.
fn side(c: &[[f32; 3]; 4], a: usize, b: usize, d: usize, u: usize, w: usize) -> i32 {
    if c[a] == c[b] || c[b] == c[d] || c[d] == c[a] {
        return 0;
    }
    let au = c[b][u] as f64 - c[a][u] as f64;
    let aw = c[b][w] as f64 - c[a][w] as f64;
    let bu = c[d][u] as f64 - c[a][u] as f64;
    let bw = c[d][w] as f64 - c[a][w] as f64;
    let area = au * bw - aw * bu;
    if area.abs() < 1.0E-6 {
        return UNCLEAR;
    }
    if area > 0.0 { 1 } else { -1 }
}
