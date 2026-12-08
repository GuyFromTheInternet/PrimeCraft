//! A corner of a model's box with its place on the skin (Java: `client.model.Vertex`).

use pc_core::Vec3;

/// A corner: its position in model units (sixteenths of a block before scaling) and its texture coordinates.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Vertex {
    pub pos: Vec3,
    pub u: f32,
    pub v: f32,
}

impl Vertex {
    pub fn new(x: f32, y: f32, z: f32, u: f32, v: f32) -> Self {
        Self { pos: Vec3::new_permanent(x as f64, y as f64, z as f64), u, v }
    }

    /// The same corner with other texture coordinates.
    pub fn remap(&self, u: f32, v: f32) -> Self {
        Self { pos: self.pos, u, v }
    }
}
