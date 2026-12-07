//! What can be seen from the camera (Java: `client.renderer.culling`: `Culler`, `Frustum`, `FrustumData`,
//! `FrustumCuller`): the six planes of the view worked out from the projection and model-view matrices, and boxes
//! tested against them.
//!
//! Java kept one frustum in a static and filled it from the render system's matrices on asking. Here a [`Frustum`] is
//! a value made from the matrices it is given. The planes come out as Java's did, float for float: the product of the
//! matrices summed in the same order, each plane divided by its normal's length, and boxes tested in doubles.

use crate::gpu::state::DrawState;
use glam::Mat4;
use pc_core::{Aabb, mth};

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

    /// `calculateFrustum`: the planes of `projection * model_view`.
    pub fn from_matrices(projection: &Mat4, model_view: &Mat4) -> Self {
        let proj = projection.to_cols_array();
        let modl = model_view.to_cols_array();
        let mut clip = [0f32; 16];
        for i in 0..4 {
            for j in 0..4 {
                clip[i * 4 + j] = modl[i * 4] * proj[j]
                    + modl[i * 4 + 1] * proj[4 + j]
                    + modl[i * 4 + 2] * proj[8 + j]
                    + modl[i * 4 + 3] * proj[12 + j];
            }
        }
        // Row 3 of the product less or plus row 0 (x), 1 (y) and 2 (z).
        let plane = |row: usize, sign: f32| -> [f32; 4] {
            let mut p = [0f32; 4];
            for (c, v) in p.iter_mut().enumerate() {
                *v = if sign < 0.0 { clip[c * 4 + 3] - clip[c * 4 + row] } else { clip[c * 4 + 3] + clip[c * 4 + row] };
            }
            let magnitude = mth::sqrt(p[0] * p[0] + p[1] * p[1] + p[2] * p[2]);
            p.map(|v| v / magnitude)
        };
        Self { planes: [plane(0, -1.0), plane(0, 1.0), plane(1, 1.0), plane(1, -1.0), plane(2, -1.0), plane(2, 1.0)] }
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
