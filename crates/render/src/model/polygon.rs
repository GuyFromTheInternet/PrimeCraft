//! One face of a model's box (Java: `client.model.Polygon`).

use super::vertex::Vertex;
use crate::tesselator::Tesselator;

/// A face: four corners in order round it, each with its texture coordinates on the 64 by 32 skin.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Polygon {
    pub vertices: [Vertex; 4],
}

impl Polygon {
    /// A face over the skin's pixels from (u0, v0) to (u1, v1), pulled in by a fiftieth of a pixel so that the
    /// texture's neighbouring pixels never bleed in. The Java's `flipNormal` was never set, so it is left out.
    pub fn new(mut vertices: [Vertex; 4], u0: i32, v0: i32, u1: i32, v1: i32) -> Self {
        let us = 0.0015625f32;
        let vs = 0.003125f32;
        vertices[0] = vertices[0].remap(u1 as f32 / 64.0 - us, v0 as f32 / 32.0 + vs);
        vertices[1] = vertices[1].remap(u0 as f32 / 64.0 + us, v0 as f32 / 32.0 + vs);
        vertices[2] = vertices[2].remap(u0 as f32 / 64.0 + us, v1 as f32 / 32.0 - vs);
        vertices[3] = vertices[3].remap(u1 as f32 / 64.0 - us, v1 as f32 / 32.0 - vs);
        Self { vertices }
    }

    /// Reverses the corners, so a mirrored box's faces still face out.
    pub fn mirror(&mut self) {
        self.vertices.reverse();
    }

    /// Adds the face to the quads being built, with its normal worked out in double from three corners.
    pub fn add_to(&self, t: &mut Tesselator, scale: f32) {
        let v0 = self.vertices[1].pos.vector_to(self.vertices[0].pos);
        let v1 = self.vertices[1].pos.vector_to(self.vertices[2].pos);
        let n = v1.cross(v0).normalize();
        t.normal(n.x as f32, n.y as f32, n.z as f32);
        for v in &self.vertices {
            t.vertex_uv(
                (v.pos.x as f32 * scale) as f64,
                (v.pos.y as f32 * scale) as f64,
                (v.pos.z as f32 * scale) as f64,
                v.u as f64,
                v.v as f64,
            );
        }
    }
}
