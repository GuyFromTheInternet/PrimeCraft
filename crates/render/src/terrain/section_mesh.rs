//! `client.renderer.terrain.SectionMesh`: what building one section gave. For each of its two layers (the solid
//! blocks, then those drawn over them: water and ice) the vertices built, if any, and whether anything was drawn; and
//! what the build noticed of the world.
//!
//! Java kept the vertices in native memory the mesh had to free. Here they are vectors, which the terrain renderer
//! hands back to the builders once it has copied them to the graphics card, so building does not allocate.

use super::quad_slicer::{self, Slots};
use super::section_visibility;
use crate::gpu::vertex_layout::Vertex;

pub const LAYERS: usize = 2;

/// See the module docs.
#[derive(Debug)]
pub struct SectionMesh {
    /// The section's least corner, in blocks.
    pub x: i32,
    pub y: i32,
    pub z: i32,
    /// The block generation the section was built with: stale once the settings that change how blocks look (fancy
    /// graphics, smooth lighting, the texture pack) have moved on. Java's `TileCopies.generation()`.
    pub generation: u32,
    /// Each layer's vertices, quads of four; empty where nothing was built.
    pub layers: [Vec<Vertex>; LAYERS],
    /// Whether a layer drew anything, as the block renderer said: a layer that drew nothing is not drawn.
    pub rendered: [bool; LAYERS],
    /// For the solid layer, which of its quads (in the order built) are faces of solid blocks: whole opaque cubes,
    /// closed with their neighbours, with nothing cut out of them (see `quad_slicer`).
    pub solid: Vec<bool>,
    /// For the solid layer once `quad_slicer` has sorted it into groups: where each group starts, in quads, the last
    /// entry where the last ends; `None` if it was not sorted (it is then drawn whole).
    pub slots: Option<Slots>,
    /// For the solid layer once sorted: the plane nearest each way's group can be seen from.
    pub bounds: [f32; 6],
    /// Which of the section's faces can be seen from which through it (see `section_visibility`).
    pub visibility: u64,
    /// Whether the build read any sky light.
    pub touched_sky: bool,
    /// How many times the build asked for something beyond the copy of the world it was given: should be none.
    pub misses: u32,
    /// How long building took, in nanoseconds.
    pub build_nanos: u64,
}

impl SectionMesh {
    pub fn new(x: i32, y: i32, z: i32, generation: u32) -> Self {
        Self {
            x,
            y,
            z,
            generation,
            layers: [Vec::new(), Vec::new()],
            rendered: [false; LAYERS],
            solid: Vec::new(),
            slots: None,
            bounds: quad_slicer::empty_bounds(),
            visibility: section_visibility::ALL,
            touched_sky: false,
            misses: 0,
            build_nanos: 0,
        }
    }

    /// Starts afresh for another section, keeping the vectors' memory.
    pub fn reset(&mut self, x: i32, y: i32, z: i32, generation: u32) {
        let [a, b] = &mut self.layers;
        a.clear();
        b.clear();
        self.solid.clear();
        let layers = std::mem::take(&mut self.layers);
        let solid = std::mem::take(&mut self.solid);
        *self = Self { layers, solid, ..Self::new(x, y, z, generation) };
    }

    /// Whether no layer has anything to draw.
    pub fn is_empty(&self) -> bool {
        !self.rendered.iter().any(|&r| r)
    }
}
