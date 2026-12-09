//! What can be seen from the camera (Java: `client.renderer.culling`: `Culler`, `Frustum`, `FrustumData`,
//! `FrustumCuller`): the six planes of the view worked out from the projection and model-view matrices, and boxes
//! tested against them.
//!
//! Java kept one frustum in a static and filled it from the render system's matrices on asking. Here a [`Frustum`] is
//! a value made from the matrices it is given. The projections are wgpu's (depth 0 to 1, `crate::gpu::matrix`), so the
//! near plane is z >= 0 where OpenGL's was z >= -w. Boxes are tested in doubles, as Java's were.

use crate::gpu::state::DrawState;
use glam::{Mat4, Vec4};
use pc_core::Aabb;

/// `Culler`: tells whether a box may be seen.
pub trait Culler {
    fn is_visible(&self, bb: &Aabb) -> bool;

    /// Where the camera is: boxes are in the world, the frustum about the camera.
    fn prepare(&mut self, x_off: f64, y_off: f64, z_off: f64);
}

/// `Frustum` and `FrustumData`: the view's six planes, each `a x + b y + c z + d` positive inside: right, left,
/// bottom, top, far, near.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frustum {
    pub planes: [[f32; 4]; 6],
}

impl Frustum {
    /// The frustum of the render system's current projection and model-view (`Frustum.getFrustum()`).
    pub fn of(state: &DrawState) -> Self {
        Self::from_matrices(state.get_projection(), state.get_model_view())
    }

    /// `calculateFrustum`: the planes of `projection * model_view`, from the rows of the product (Gribb and Hartmann):
    /// w - x, w + x, w + y, w - y and w - z for the right, left, bottom, top and far planes, and z alone for the near
    /// one. Each is divided by its normal's length.
    pub fn from_matrices(projection: &Mat4, model_view: &Mat4) -> Self {
        let clip = *projection * *model_view;
        let (x, y, z, w) = (clip.row(0), clip.row(1), clip.row(2), clip.row(3));
        let plane = |p: Vec4| -> [f32; 4] { (p / p.truncate().length()).into() };
        Self { planes: [plane(w - x), plane(w + x), plane(w + y), plane(w - y), plane(w - z), plane(z)] }
    }

    /// `cubeInFrustum`: whether a box may be inside: false only when all eight corners are outside one plane.
    pub fn cube_in_frustum(&self, x1: f64, y1: f64, z1: f64, x2: f64, y2: f64, z2: f64) -> bool {
        for p in &self.planes {
            let (a, b, c, d) = (p[0] as f64, p[1] as f64, p[2] as f64, p[3] as f64);
            let inside = |x: f64, y: f64, z: f64| a * x + b * y + c * z + d > 0.0;
            if !inside(x1, y1, z1)
                && !inside(x2, y1, z1)
                && !inside(x1, y2, z1)
                && !inside(x2, y2, z1)
                && !inside(x1, y1, z2)
                && !inside(x2, y1, z2)
                && !inside(x1, y2, z2)
                && !inside(x2, y2, z2)
            {
                return false;
            }
        }
        true
    }
}

/// `FrustumCuller`: the frustum, with the camera's place taken off the boxes it is asked about.
#[derive(Clone, Copy, Debug, Default)]
pub struct FrustumCuller {
    pub frustum: Frustum,
    x_off: f64,
    y_off: f64,
    z_off: f64,
}

impl FrustumCuller {
    pub fn new(frustum: Frustum) -> Self {
        Self { frustum, ..Self::default() }
    }

    pub fn cube_in_frustum(&self, x0: f64, y0: f64, z0: f64, x1: f64, y1: f64, z1: f64) -> bool {
        self.frustum.cube_in_frustum(
            x0 - self.x_off,
            y0 - self.y_off,
            z0 - self.z_off,
            x1 - self.x_off,
            y1 - self.y_off,
            z1 - self.z_off,
        )
    }
}

impl Culler for FrustumCuller {
    fn is_visible(&self, bb: &Aabb) -> bool {
        self.cube_in_frustum(bb.x0, bb.y0, bb.z0, bb.x1, bb.y1, bb.z1)
    }

    fn prepare(&mut self, x_off: f64, y_off: f64, z_off: f64) {
        self.x_off = x_off;
        self.y_off = y_off;
        self.z_off = z_off;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpu::matrix;

    #[test]
    fn a_box_ahead_is_seen_and_one_behind_is_not() {
        let mut proj = Mat4::IDENTITY;
        matrix::perspective(&mut proj, 70.0, 16.0 / 9.0, 0.05, 256.0);
        // Looking down -z from the origin.
        let mut culler = FrustumCuller::new(Frustum::from_matrices(&proj, &Mat4::IDENTITY));
        culler.prepare(100.0, 64.0, 100.0);
        assert!(culler.is_visible(&Aabb::new(99.0, 63.0, 80.0, 101.0, 65.0, 82.0)));
        assert!(!culler.is_visible(&Aabb::new(99.0, 63.0, 110.0, 101.0, 65.0, 112.0)));
        assert!(!culler.is_visible(&Aabb::new(99.0, 63.0, -300.0, 101.0, 65.0, -290.0)));
        assert!(!culler.is_visible(&Aabb::new(160.0, 63.0, 80.0, 162.0, 65.0, 82.0)));
    }
}
