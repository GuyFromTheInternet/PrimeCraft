//! Matrices on glam (Java: `gpu.Matrix4f` and `gpu.MatrixStack`).
//!
//! A [`Mat4`] is stored by columns, as the Java `Matrix4f` was, and as OpenGL takes it. The operations here are the
//! Java's, statement for statement, on a `Mat4`'s floats: each multiplies on the right, as OpenGL's old matrix
//! functions did (`translate` then `rotate` moves the origin first and rotates about the moved origin), and sums in the
//! Java's order, so a matrix built here has the same bits as the Java game's. glam's own operators sum in another order
//! and may differ in the last bit; use these where the result should match the Java's.
//!
//! [`MatrixStack`] is the stack, a `Vec<Mat4>` whose top is the current transform. Nothing is global: a renderer owns
//! the stacks it uses, as `RenderSystem`'s model-view, projection and texture stacks were.

use glam::Mat4;

/// `this = this * other`.
pub fn multiply(m: &mut Mat4, other: &Mat4) {
    let b = other.to_cols_array();
    multiply_array(m, &b);
}

fn multiply_array(m: &mut Mat4, b: &[f32; 16]) {
    let a: &mut [f32; 16] = m.as_mut();
    let (a00, a01, a02, a03) = (a[0], a[4], a[8], a[12]);
    let (a10, a11, a12, a13) = (a[1], a[5], a[9], a[13]);
    let (a20, a21, a22, a23) = (a[2], a[6], a[10], a[14]);
    let (a30, a31, a32, a33) = (a[3], a[7], a[11], a[15]);
    for c in 0..4 {
        let (b0, b1, b2, b3) = (b[c * 4], b[c * 4 + 1], b[c * 4 + 2], b[c * 4 + 3]);
        a[c * 4] = a00 * b0 + a01 * b1 + a02 * b2 + a03 * b3;
        a[c * 4 + 1] = a10 * b0 + a11 * b1 + a12 * b2 + a13 * b3;
        a[c * 4 + 2] = a20 * b0 + a21 * b1 + a22 * b2 + a23 * b3;
        a[c * 4 + 3] = a30 * b0 + a31 * b1 + a32 * b2 + a33 * b3;
    }
}

pub fn translate(m: &mut Mat4, x: f32, y: f32, z: f32) {
    let a: &mut [f32; 16] = m.as_mut();
    a[12] += a[0] * x + a[4] * y + a[8] * z;
    a[13] += a[1] * x + a[5] * y + a[9] * z;
    a[14] += a[2] * x + a[6] * y + a[10] * z;
    a[15] += a[3] * x + a[7] * y + a[11] * z;
}

pub fn scale(m: &mut Mat4, x: f32, y: f32, z: f32) {
    let a: &mut [f32; 16] = m.as_mut();
    for r in 0..4 {
        a[r] *= x;
        a[4 + r] *= y;
        a[8 + r] *= z;
    }
}

/// Rotates by an angle in degrees about an axis through the origin, counter-clockwise looking down the axis, as
/// glRotatef did.
pub fn rotate(m: &mut Mat4, degrees: f32, x: f32, y: f32, z: f32) {
    let len = (x * x + y * y + z * z).sqrt();
    if len == 0.0 || degrees == 0.0 {
        return;
    }
    let (x, y, z) = (x / len, y / len, z / len);
    let rad = (degrees as f64).to_radians();
    // The JVM's Math.cos and Math.sin, not the platform's: near a right angle they differ in more than the last bit.
    let c = pc_core::java::cos(rad) as f32;
    let s = pc_core::java::sin(rad) as f32;
    let t = 1.0 - c;
    // The rotation as columns, then this = this * R, using only the 3x3 part.
    let (r00, r10, r20) = (t * x * x + c, t * x * y + s * z, t * x * z - s * y);
    let (r01, r11, r21) = (t * x * y - s * z, t * y * y + c, t * y * z + s * x);
    let (r02, r12, r22) = (t * x * z + s * y, t * y * z - s * x, t * z * z + c);
    let a: &mut [f32; 16] = m.as_mut();
    for r in 0..4 {
        let (c0, c1, c2) = (a[r], a[4 + r], a[8 + r]);
        a[r] = c0 * r00 + c1 * r10 + c2 * r20;
        a[4 + r] = c0 * r01 + c1 * r11 + c2 * r21;
        a[8 + r] = c0 * r02 + c1 * r12 + c2 * r22;
    }
}

/// Multiplies by an orthographic projection, as glOrtho did (OpenGL's depth range, -1 to 1: the core shaders turn it
/// into wgpu's).
pub fn ortho(m: &mut Mat4, left: f64, right: f64, bottom: f64, top: f64, near: f64, far: f64) {
    let mut o = [0.0f32; 16];
    o[0] = (2.0 / (right - left)) as f32;
    o[5] = (2.0 / (top - bottom)) as f32;
    o[10] = (-2.0 / (far - near)) as f32;
    o[12] = (-(right + left) / (right - left)) as f32;
    o[13] = (-(top + bottom) / (top - bottom)) as f32;
    o[14] = (-(far + near) / (far - near)) as f32;
    o[15] = 1.0;
    multiply_array(m, &o);
}

/// Multiplies by a perspective projection with a vertical field of view in degrees, as gluPerspective did (OpenGL's
/// depth range).
pub fn perspective(m: &mut Mat4, fov_y: f32, aspect: f32, near: f32, far: f32) {
    let f = (1.0 / ((fov_y as f64).to_radians() / 2.0).tan()) as f32;
    let mut p = [0.0f32; 16];
    p[0] = f / aspect;
    p[5] = f;
    p[10] = (far + near) / (near - far);
    p[11] = -1.0;
    p[14] = 2.0 * far * near / (near - far);
    multiply_array(m, &p);
}

/// Inverts a matrix in place; a singular one is left as it was. Returns whether it could be inverted.
pub fn invert(m: &mut Mat4) -> bool {
    let a = m.to_cols_array();
    let mut inv = [0.0f32; 16];
    inv[0] =
        a[5] * a[10] * a[15] - a[5] * a[11] * a[14] - a[9] * a[6] * a[15] + a[9] * a[7] * a[14] + a[13] * a[6] * a[11]
            - a[13] * a[7] * a[10];
    inv[4] =
        -a[4] * a[10] * a[15] + a[4] * a[11] * a[14] + a[8] * a[6] * a[15] - a[8] * a[7] * a[14] - a[12] * a[6] * a[11]
            + a[12] * a[7] * a[10];
    inv[8] =
        a[4] * a[9] * a[15] - a[4] * a[11] * a[13] - a[8] * a[5] * a[15] + a[8] * a[7] * a[13] + a[12] * a[5] * a[11]
            - a[12] * a[7] * a[9];
    inv[12] =
        -a[4] * a[9] * a[14] + a[4] * a[10] * a[13] + a[8] * a[5] * a[14] - a[8] * a[6] * a[13] - a[12] * a[5] * a[10]
            + a[12] * a[6] * a[9];
    inv[1] =
        -a[1] * a[10] * a[15] + a[1] * a[11] * a[14] + a[9] * a[2] * a[15] - a[9] * a[3] * a[14] - a[13] * a[2] * a[11]
            + a[13] * a[3] * a[10];
    inv[5] =
        a[0] * a[10] * a[15] - a[0] * a[11] * a[14] - a[8] * a[2] * a[15] + a[8] * a[3] * a[14] + a[12] * a[2] * a[11]
            - a[12] * a[3] * a[10];
    inv[9] =
        -a[0] * a[9] * a[15] + a[0] * a[11] * a[13] + a[8] * a[1] * a[15] - a[8] * a[3] * a[13] - a[12] * a[1] * a[11]
            + a[12] * a[3] * a[9];
    inv[13] =
        a[0] * a[9] * a[14] - a[0] * a[10] * a[13] - a[8] * a[1] * a[14] + a[8] * a[2] * a[13] + a[12] * a[1] * a[10]
            - a[12] * a[2] * a[9];
    inv[2] =
        a[1] * a[6] * a[15] - a[1] * a[7] * a[14] - a[5] * a[2] * a[15] + a[5] * a[3] * a[14] + a[13] * a[2] * a[7]
            - a[13] * a[3] * a[6];
    inv[6] =
        -a[0] * a[6] * a[15] + a[0] * a[7] * a[14] + a[4] * a[2] * a[15] - a[4] * a[3] * a[14] - a[12] * a[2] * a[7]
            + a[12] * a[3] * a[6];
    inv[10] =
        a[0] * a[5] * a[15] - a[0] * a[7] * a[13] - a[4] * a[1] * a[15] + a[4] * a[3] * a[13] + a[12] * a[1] * a[7]
            - a[12] * a[3] * a[5];
    inv[14] =
        -a[0] * a[5] * a[14] + a[0] * a[6] * a[13] + a[4] * a[1] * a[14] - a[4] * a[2] * a[13] - a[12] * a[1] * a[6]
            + a[12] * a[2] * a[5];
    inv[3] =
        -a[1] * a[6] * a[11] + a[1] * a[7] * a[10] + a[5] * a[2] * a[11] - a[5] * a[3] * a[10] - a[9] * a[2] * a[7]
            + a[9] * a[3] * a[6];
    inv[7] = a[0] * a[6] * a[11] - a[0] * a[7] * a[10] - a[4] * a[2] * a[11] + a[4] * a[3] * a[10] + a[8] * a[2] * a[7]
        - a[8] * a[3] * a[6];
    inv[11] = -a[0] * a[5] * a[11] + a[0] * a[7] * a[9] + a[4] * a[1] * a[11] - a[4] * a[3] * a[9] - a[8] * a[1] * a[7]
        + a[8] * a[3] * a[5];
    inv[15] = a[0] * a[5] * a[10] - a[0] * a[6] * a[9] - a[4] * a[1] * a[10] + a[4] * a[2] * a[9] + a[8] * a[1] * a[6]
        - a[8] * a[2] * a[5];
    let det = a[0] * inv[0] + a[1] * inv[4] + a[2] * inv[8] + a[3] * inv[12];
    if det == 0.0 {
        return false;
    }
    let d = 1.0 / det;
    *m = Mat4::from_cols_array(&inv.map(|v| v * d));
    true
}

/// The matrix that turns normals the way `m` turns geometry, the inverse transpose of its 3x3 part, by columns, each
/// padded to four floats as a WGSL `mat3x3<f32>` is laid out. Scaling, even by different amounts on each axis, leaves
/// normals at right angles. A singular matrix gives zeros, as in the Java.
pub fn normal_matrix(m: &Mat4) -> [[f32; 4]; 3] {
    let a = m.to_cols_array();
    let (a00, a01, a02) = (a[0], a[4], a[8]);
    let (a10, a11, a12) = (a[1], a[5], a[9]);
    let (a20, a21, a22) = (a[2], a[6], a[10]);
    let c00 = a11 * a22 - a12 * a21;
    let c01 = a12 * a20 - a10 * a22;
    let c02 = a10 * a21 - a11 * a20;
    let det = a00 * c00 + a01 * c01 + a02 * c02;
    let d = if det == 0.0 { 0.0 } else { 1.0 / det };
    // The inverse transpose is the cofactor matrix over the determinant: element (row i, column j) is the cofactor
    // of a_ij. Stored by columns, so column j holds C_0j, C_1j, C_2j.
    [
        [c00 * d, (a02 * a21 - a01 * a22) * d, (a01 * a12 - a02 * a11) * d, 0.0],
        [c01 * d, (a00 * a22 - a02 * a20) * d, (a02 * a10 - a00 * a12) * d, 0.0],
        [c02 * d, (a01 * a20 - a00 * a21) * d, (a00 * a11 - a01 * a10) * d, 0.0],
    ]
}

/// Transforms a point (or a direction, with `w` 0): x, y, z and w.
pub fn transform(m: &Mat4, x: f32, y: f32, z: f32, w: f32) -> [f32; 4] {
    let a = m.to_cols_array();
    [
        a[0] * x + a[4] * y + a[8] * z + a[12] * w,
        a[1] * x + a[5] * y + a[9] * z + a[13] * w,
        a[2] * x + a[6] * y + a[10] * z + a[14] * w,
        a[3] * x + a[7] * y + a[11] * z + a[15] * w,
    ]
}

/// A direction turned by a model-view matrix and made a unit vector, the way glLight placed its lights
/// (`RenderSystem.eyeDirection`).
pub fn eye_direction(m: &Mat4, x: f32, y: f32, z: f32) -> [f32; 3] {
    let a = m.to_cols_array();
    let mut ex = a[0] * x + a[4] * y + a[8] * z;
    let mut ey = a[1] * x + a[5] * y + a[9] * z;
    let mut ez = a[2] * x + a[6] * y + a[10] * z;
    let len = (ex * ex + ey * ey + ez * ez).sqrt();
    if len > 0.0 {
        ex /= len;
        ey /= len;
        ez /= len;
    }
    [ex, ey, ez]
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
    use glam::Vec3;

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
    fn projections_are_opengl_ones() {
        let mut p = Mat4::IDENTITY;
        perspective(&mut p, 70.0, 16.0 / 9.0, 0.05, 256.0);
        let near = transform(&p, 0.0, 0.0, -0.05, 1.0);
        let far = transform(&p, 0.0, 0.0, -256.0, 1.0);
        assert!((near[2] / near[3] + 1.0).abs() < 1e-4 && (far[2] / far[3] - 1.0).abs() < 1e-4);
        let mut o = Mat4::IDENTITY;
        ortho(&mut o, 0.0, 854.0, 480.0, 0.0, 1000.0, 3000.0);
        assert_eq!(transform(&o, 0.0, 0.0, -1000.0, 1.0)[..2], [-1.0, 1.0]);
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
