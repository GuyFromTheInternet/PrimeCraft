//! Matrices on glam (Java: `gpu.Matrix4f` and `gpu.MatrixStack`).
//!
//! A [`Mat4`] is stored by columns. The operations keep the Java renderer's calls, so its code ports line for line:
//! each multiplies on the right, as OpenGL's old matrix functions did (`translate` then `rotate` moves the origin first
//! and rotates about the moved origin). The arithmetic is glam's, and the projections are wgpu's: depth from 0 at the
//! near plane to 1 at the far one, where OpenGL's ran from -1 to 1.
//!
//! [`MatrixStack`] is the stack, a `Vec<Mat4>` whose top is the current transform. Nothing is global: a renderer owns
//! the stacks it uses, as `RenderSystem`'s model-view, projection and texture stacks were.

use glam::{DMat3, DVec3, Mat3, Mat4, Vec3, Vec4};

/// `this = this * other`.
pub fn multiply(m: &mut Mat4, other: &Mat4) {
    *m *= *other;
}

pub fn translate(m: &mut Mat4, x: f32, y: f32, z: f32) {
    *m *= Mat4::from_translation(Vec3::new(x, y, z));
}

pub fn scale(m: &mut Mat4, x: f32, y: f32, z: f32) {
    *m *= Mat4::from_scale(Vec3::new(x, y, z));
}

/// Rotates by an angle in degrees about an axis through the origin, counter-clockwise looking down the axis, as
/// glRotatef did. The rotation is worked out in f64 and rounded to f32 once: the animations turn by angles of many
/// turns, and in f32 their sines and cosines lose digits.
pub fn rotate(m: &mut Mat4, degrees: f32, x: f32, y: f32, z: f32) {
    let axis = DVec3::new(x.into(), y.into(), z.into());
    if axis == DVec3::ZERO || degrees == 0.0 {
        return;
    }
    let rotation = DMat3::from_axis_angle(axis.normalize(), f64::from(degrees).to_radians());
    *m *= Mat4::from_mat3(rotation.as_mat3());
}

/// Multiplies by an orthographic projection with glOrtho's arguments, into wgpu's depth range.
pub fn ortho(m: &mut Mat4, left: f64, right: f64, bottom: f64, top: f64, near: f64, far: f64) {
    let [l, r, b, t, n, f] = [left, right, bottom, top, near, far].map(|v| v as f32);
    *m *= Mat4::orthographic_rh(l, r, b, t, n, f);
}

/// Multiplies by a perspective projection with gluPerspective's arguments (a vertical field of view in degrees), into
/// wgpu's depth range.
pub fn perspective(m: &mut Mat4, fov_y: f32, aspect: f32, near: f32, far: f32) {
    *m *= Mat4::perspective_rh(fov_y.to_radians(), aspect, near, far);
}

/// Inverts a matrix in place; a singular one is left as it was. Returns whether it could be inverted.
pub fn invert(m: &mut Mat4) -> bool {
    if m.determinant() == 0.0 {
        return false;
    }
    *m = m.inverse();
    true
}

/// The matrix that turns normals the way `m` turns geometry, the inverse transpose of its 3x3 part, by columns, each
/// padded to four floats as a WGSL `mat3x3<f32>` is laid out. Scaling, even by different amounts on each axis, leaves
/// normals at right angles. A singular matrix gives zeros, as in the Java.
pub fn normal_matrix(m: &Mat4) -> [[f32; 4]; 3] {
    let a = Mat3::from_mat4(*m);
    if a.determinant() == 0.0 {
        return [[0.0; 4]; 3];
    }
    let n = a.inverse().transpose();
    [n.x_axis.extend(0.0).into(), n.y_axis.extend(0.0).into(), n.z_axis.extend(0.0).into()]
}

/// Transforms a point (or a direction, with `w` 0): x, y, z and w.
pub fn transform(m: &Mat4, x: f32, y: f32, z: f32, w: f32) -> [f32; 4] {
    (*m * Vec4::new(x, y, z, w)).into()
}

/// A direction turned by a model-view matrix and made a unit vector, the way glLight placed its lights
/// (`RenderSystem.eyeDirection`).
pub fn eye_direction(m: &Mat4, x: f32, y: f32, z: f32) -> [f32; 3] {
    m.transform_vector3(Vec3::new(x, y, z)).normalize_or_zero().into()
}

/// A stack of matrices whose top is the current transform; push saves it, pop returns to what was saved.
#[derive(Clone, Debug)]
pub struct MatrixStack {
    stack: Vec<Mat4>,
    capacity: usize,
    name: &'static str,
    version: u64,
}

impl MatrixStack {
    /// A stack holding the identity, at most `capacity` deep, as the Java's were (model-view 64, projection 16,
    /// texture 8). `name` is for the panic when it overflows.
    pub fn new(name: &'static str, capacity: usize) -> Self {
        let mut stack = Vec::with_capacity(capacity);
        stack.push(Mat4::IDENTITY);
        Self { stack, capacity, name, version: 0 }
    }

    /// The current matrix.
    pub fn top(&self) -> &Mat4 {
        self.stack.last().expect("a matrix stack is never empty")
    }

    /// The current matrix, to change in place; counts as a change (see [`Self::version`]).
    pub fn top_mut(&mut self) -> &mut Mat4 {
        self.version += 1;
        self.stack.last_mut().expect("a matrix stack is never empty")
    }

    /// Raised whenever the current matrix may have changed, so that what is worked out from it (the normal matrix) is
    /// worked out again only then.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// How many matrices have been pushed and not popped.
    pub fn depth(&self) -> usize {
        self.stack.len() - 1
    }

    /// Saves the current matrix. Pushing past the stack's capacity is a bug, as it was in Java.
    pub fn push(&mut self) {
        assert!(self.stack.len() < self.capacity, "the {} matrix stack is full ({} deep)", self.name, self.capacity);
        let top = *self.top();
        self.stack.push(top);
    }

    /// Returns to the matrix saved by the last push. Popping more than was pushed is a bug, as it was in Java.
    pub fn pop(&mut self) {
        assert!(self.stack.len() > 1, "popped more {} matrices than were pushed", self.name);
        self.stack.pop();
        self.version += 1;
    }

    pub fn load_identity(&mut self) {
        *self.top_mut() = Mat4::IDENTITY;
    }

    pub fn load(&mut self, m: Mat4) {
        *self.top_mut() = m;
    }

    pub fn translate(&mut self, x: f32, y: f32, z: f32) {
        translate(self.top_mut(), x, y, z);
    }

    pub fn rotate(&mut self, degrees: f32, x: f32, y: f32, z: f32) {
        rotate(self.top_mut(), degrees, x, y, z);
    }

    pub fn scale(&mut self, x: f32, y: f32, z: f32) {
        scale(self.top_mut(), x, y, z);
    }

    pub fn multiply(&mut self, m: &Mat4) {
        multiply(self.top_mut(), m);
    }

    pub fn ortho(&mut self, left: f64, right: f64, bottom: f64, top: f64, near: f64, far: f64) {
        ortho(self.top_mut(), left, right, bottom, top, near, far);
    }

    pub fn perspective(&mut self, fov_y: f32, aspect: f32, near: f32, far: f32) {
        perspective(self.top_mut(), fov_y, aspect, near, far);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: &Mat4, b: &Mat4) -> bool {
        a.to_cols_array().iter().zip(b.to_cols_array()).all(|(x, y)| (x - y).abs() < 1e-5)
    }

    #[test]
    fn operations_multiply_on_the_right_as_opengl_did() {
        let mut m = Mat4::IDENTITY;
        translate(&mut m, 1.0, 2.0, 3.0);
        rotate(&mut m, 90.0, 0.0, 1.0, 0.0);
        scale(&mut m, 2.0, 2.0, 2.0);
        let expected = Mat4::from_translation(Vec3::new(1.0, 2.0, 3.0))
            * Mat4::from_rotation_y(90f32.to_radians())
            * Mat4::from_scale(Vec3::splat(2.0));
        assert!(close(&m, &expected), "{m:?}\n{expected:?}");
        let mut inverse = m;
        assert!(invert(&mut inverse));
        assert!(close(&(m * inverse), &Mat4::IDENTITY));
    }

    #[test]
    fn projections_are_wgpus() {
        let mut p = Mat4::IDENTITY;
        perspective(&mut p, 70.0, 16.0 / 9.0, 0.05, 256.0);
        let near = transform(&p, 0.0, 0.0, -0.05, 1.0);
        let far = transform(&p, 0.0, 0.0, -256.0, 1.0);
        assert!((near[2] / near[3]).abs() < 1e-4 && (far[2] / far[3] - 1.0).abs() < 1e-4);
        let mut o = Mat4::IDENTITY;
        ortho(&mut o, 0.0, 854.0, 480.0, 0.0, 1000.0, 3000.0);
        let corner = transform(&o, 0.0, 0.0, -1000.0, 1.0);
        assert!((corner[0] + 1.0).abs() < 1e-6 && (corner[1] - 1.0).abs() < 1e-6, "{corner:?}");
        assert!(corner[2].abs() < 1e-6);
        assert!((transform(&o, 0.0, 0.0, -3000.0, 1.0)[2] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn normal_matrix_undoes_uneven_scale() {
        let mut m = Mat4::IDENTITY;
        scale(&mut m, 2.0, 1.0, 4.0);
        let n = normal_matrix(&m);
        assert_eq!(n[0][0], 0.5);
        assert_eq!(n[1][1], 1.0);
        assert_eq!(n[2][2], 0.25);
        assert_eq!(normal_matrix(&Mat4::ZERO), [[0.0; 4]; 3]);
    }

    #[test]
    fn stack_saves_and_restores() {
        let mut s = MatrixStack::new("test", 4);
        s.push();
        s.translate(1.0, 0.0, 0.0);
        assert_eq!(s.depth(), 1);
        s.pop();
        assert_eq!(*s.top(), Mat4::IDENTITY);
    }

    #[test]
    #[should_panic(expected = "popped more")]
    fn popping_too_far_is_a_bug() {
        MatrixStack::new("test", 4).pop();
    }
}
