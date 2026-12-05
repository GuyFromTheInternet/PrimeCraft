package net.minecraft.client.renderer.gpu;

import java.nio.FloatBuffer;

/**
 * A 4x4 float matrix, stored by columns as OpenGL takes it ({@code m[column * 4 + row]}). Operations that take a
 * second transform multiply it on the right, as OpenGL's old matrix functions did: {@code translate} then
 * {@code rotate} moves the origin first and rotates about the moved origin.
 */
public final class Matrix4f {
    final float[] m = new float[16];

    public Matrix4f() {
        this.identity();
    }

    public Matrix4f(Matrix4f other) {
        this.set(other);
    }

    public Matrix4f identity() {
        float[] a = this.m;
        for (int i = 0; i < 16; i++) {
            a[i] = 0.0F;
        }

        a[0] = a[5] = a[10] = a[15] = 1.0F;
        return this;
    }

    public Matrix4f set(Matrix4f other) {
        System.arraycopy(other.m, 0, this.m, 0, 16);
        return this;
    }

    /** The element at a row and column. */
    public float get(int row, int column) {
        return this.m[column * 4 + row];
    }

    /** This = this * other. */
    public Matrix4f multiply(Matrix4f other) {
        return this.multiply(other.m);
    }

    private Matrix4f multiply(float[] b) {
        float[] a = this.m;
        float a00 = a[0], a01 = a[4], a02 = a[8], a03 = a[12];
        float a10 = a[1], a11 = a[5], a12 = a[9], a13 = a[13];
        float a20 = a[2], a21 = a[6], a22 = a[10], a23 = a[14];
        float a30 = a[3], a31 = a[7], a32 = a[11], a33 = a[15];
        for (int c = 0; c < 4; c++) {
            float b0 = b[c * 4], b1 = b[c * 4 + 1], b2 = b[c * 4 + 2], b3 = b[c * 4 + 3];
            a[c * 4] = a00 * b0 + a01 * b1 + a02 * b2 + a03 * b3;
            a[c * 4 + 1] = a10 * b0 + a11 * b1 + a12 * b2 + a13 * b3;
            a[c * 4 + 2] = a20 * b0 + a21 * b1 + a22 * b2 + a23 * b3;
            a[c * 4 + 3] = a30 * b0 + a31 * b1 + a32 * b2 + a33 * b3;
        }

        return this;
    }

    public Matrix4f translate(float x, float y, float z) {
        float[] a = this.m;
        a[12] += a[0] * x + a[4] * y + a[8] * z;
        a[13] += a[1] * x + a[5] * y + a[9] * z;
        a[14] += a[2] * x + a[6] * y + a[10] * z;
        a[15] += a[3] * x + a[7] * y + a[11] * z;
        return this;
    }

    public Matrix4f scale(float x, float y, float z) {
        float[] a = this.m;
        for (int r = 0; r < 4; r++) {
            a[r] *= x;
            a[4 + r] *= y;
            a[8 + r] *= z;
        }

        return this;
    }

    /** Rotates by an angle in degrees about an axis through the origin, counter-clockwise looking down the axis. */
    public Matrix4f rotate(float degrees, float x, float y, float z) {
        float len = (float)Math.sqrt(x * x + y * y + z * z);
        if (len == 0.0F || degrees == 0.0F) {
            return this;
        }

        x /= len;
        y /= len;
        z /= len;
        double rad = Math.toRadians(degrees);
        float c = (float)Math.cos(rad);
        float s = (float)Math.sin(rad);
        float t = 1.0F - c;
        // The rotation as columns, then this = this * R, using only the 3x3 part.
        float r00 = t * x * x + c, r10 = t * x * y + s * z, r20 = t * x * z - s * y;
        float r01 = t * x * y - s * z, r11 = t * y * y + c, r21 = t * y * z + s * x;
        float r02 = t * x * z + s * y, r12 = t * y * z - s * x, r22 = t * z * z + c;
        float[] a = this.m;
        for (int r = 0; r < 4; r++) {
            float c0 = a[r], c1 = a[4 + r], c2 = a[8 + r];
            a[r] = c0 * r00 + c1 * r10 + c2 * r20;
            a[4 + r] = c0 * r01 + c1 * r11 + c2 * r21;
            a[8 + r] = c0 * r02 + c1 * r12 + c2 * r22;
        }

        return this;
    }

    /** Multiplies by an orthographic projection, as glOrtho did. */
    public Matrix4f ortho(double left, double right, double bottom, double top, double near, double far) {
        float[] o = new float[16];
        o[0] = (float)(2.0 / (right - left));
        o[5] = (float)(2.0 / (top - bottom));
        o[10] = (float)(-2.0 / (far - near));
        o[12] = (float)(-(right + left) / (right - left));
        o[13] = (float)(-(top + bottom) / (top - bottom));
        o[14] = (float)(-(far + near) / (far - near));
        o[15] = 1.0F;
        return this.multiply(o);
    }

    /** Multiplies by a perspective projection with a vertical field of view in degrees, as gluPerspective did. */
    public Matrix4f perspective(float fovY, float aspect, float near, float far) {
        float f = (float)(1.0 / Math.tan(Math.toRadians(fovY) / 2.0));
        float[] p = new float[16];
        p[0] = f / aspect;
        p[5] = f;
        p[10] = (far + near) / (near - far);
        p[11] = -1.0F;
        p[14] = 2.0F * far * near / (near - far);
        return this.multiply(p);
    }

    /** Inverts this matrix in place; a singular matrix is left as it was. Returns whether it could be inverted. */
    public boolean invert() {
        float[] a = this.m;
        float[] inv = new float[16];
        inv[0] = a[5] * a[10] * a[15] - a[5] * a[11] * a[14] - a[9] * a[6] * a[15] + a[9] * a[7] * a[14] + a[13] * a[6] * a[11] - a[13] * a[7] * a[10];
        inv[4] = -a[4] * a[10] * a[15] + a[4] * a[11] * a[14] + a[8] * a[6] * a[15] - a[8] * a[7] * a[14] - a[12] * a[6] * a[11] + a[12] * a[7] * a[10];
        inv[8] = a[4] * a[9] * a[15] - a[4] * a[11] * a[13] - a[8] * a[5] * a[15] + a[8] * a[7] * a[13] + a[12] * a[5] * a[11] - a[12] * a[7] * a[9];
        inv[12] = -a[4] * a[9] * a[14] + a[4] * a[10] * a[13] + a[8] * a[5] * a[14] - a[8] * a[6] * a[13] - a[12] * a[5] * a[10] + a[12] * a[6] * a[9];
        inv[1] = -a[1] * a[10] * a[15] + a[1] * a[11] * a[14] + a[9] * a[2] * a[15] - a[9] * a[3] * a[14] - a[13] * a[2] * a[11] + a[13] * a[3] * a[10];
        inv[5] = a[0] * a[10] * a[15] - a[0] * a[11] * a[14] - a[8] * a[2] * a[15] + a[8] * a[3] * a[14] + a[12] * a[2] * a[11] - a[12] * a[3] * a[10];
        inv[9] = -a[0] * a[9] * a[15] + a[0] * a[11] * a[13] + a[8] * a[1] * a[15] - a[8] * a[3] * a[13] - a[12] * a[1] * a[11] + a[12] * a[3] * a[9];
        inv[13] = a[0] * a[9] * a[14] - a[0] * a[10] * a[13] - a[8] * a[1] * a[14] + a[8] * a[2] * a[13] + a[12] * a[1] * a[10] - a[12] * a[2] * a[9];
        inv[2] = a[1] * a[6] * a[15] - a[1] * a[7] * a[14] - a[5] * a[2] * a[15] + a[5] * a[3] * a[14] + a[13] * a[2] * a[7] - a[13] * a[3] * a[6];
        inv[6] = -a[0] * a[6] * a[15] + a[0] * a[7] * a[14] + a[4] * a[2] * a[15] - a[4] * a[3] * a[14] - a[12] * a[2] * a[7] + a[12] * a[3] * a[6];
        inv[10] = a[0] * a[5] * a[15] - a[0] * a[7] * a[13] - a[4] * a[1] * a[15] + a[4] * a[3] * a[13] + a[12] * a[1] * a[7] - a[12] * a[3] * a[5];
        inv[14] = -a[0] * a[5] * a[14] + a[0] * a[6] * a[13] + a[4] * a[1] * a[14] - a[4] * a[2] * a[13] - a[12] * a[1] * a[6] + a[12] * a[2] * a[5];
        inv[3] = -a[1] * a[6] * a[11] + a[1] * a[7] * a[10] + a[5] * a[2] * a[11] - a[5] * a[3] * a[10] - a[9] * a[2] * a[7] + a[9] * a[3] * a[6];
        inv[7] = a[0] * a[6] * a[11] - a[0] * a[7] * a[10] - a[4] * a[2] * a[11] + a[4] * a[3] * a[10] + a[8] * a[2] * a[7] - a[8] * a[3] * a[6];
        inv[11] = -a[0] * a[5] * a[11] + a[0] * a[7] * a[9] + a[4] * a[1] * a[11] - a[4] * a[3] * a[9] - a[8] * a[1] * a[7] + a[8] * a[3] * a[5];
        inv[15] = a[0] * a[5] * a[10] - a[0] * a[6] * a[9] - a[4] * a[1] * a[10] + a[4] * a[2] * a[9] + a[8] * a[1] * a[6] - a[8] * a[2] * a[5];
        float det = a[0] * inv[0] + a[1] * inv[4] + a[2] * inv[8] + a[3] * inv[12];
        if (det == 0.0F) {
            return false;
        }

        float d = 1.0F / det;
        for (int i = 0; i < 16; i++) {
            a[i] = inv[i] * d;
        }

        return true;
    }

    /**
     * Writes the matrix that turns normals the way this one turns geometry, the inverse transpose of its 3x3 part,
     * into nine floats by columns. Scaling, even by different amounts on each axis, leaves normals at right angles.
     */
    public void normalMatrix(float[] out) {
        float[] a = this.m;
        float a00 = a[0], a01 = a[4], a02 = a[8];
        float a10 = a[1], a11 = a[5], a12 = a[9];
        float a20 = a[2], a21 = a[6], a22 = a[10];
        float c00 = a11 * a22 - a12 * a21;
        float c01 = a12 * a20 - a10 * a22;
        float c02 = a10 * a21 - a11 * a20;
        float det = a00 * c00 + a01 * c01 + a02 * c02;
        float d = det == 0.0F ? 0.0F : 1.0F / det;
        // The inverse transpose is the cofactor matrix over the determinant: element (row i, column j) is the cofactor
        // of a_ij. Stored by columns, so out[j * 3 + i] = C_ij / det.
        out[0] = c00 * d;
        out[1] = (a02 * a21 - a01 * a22) * d;
        out[2] = (a01 * a12 - a02 * a11) * d;
        out[3] = c01 * d;
        out[4] = (a00 * a22 - a02 * a20) * d;
        out[5] = (a02 * a10 - a00 * a12) * d;
        out[6] = c02 * d;
        out[7] = (a01 * a20 - a00 * a21) * d;
        out[8] = (a00 * a11 - a01 * a10) * d;
    }

    /** Transforms a point (w = 1); writes x, y, z, w into {@code out}. */
    public void transform(float x, float y, float z, float w, float[] out) {
        float[] a = this.m;
        out[0] = a[0] * x + a[4] * y + a[8] * z + a[12] * w;
        out[1] = a[1] * x + a[5] * y + a[9] * z + a[13] * w;
        out[2] = a[2] * x + a[6] * y + a[10] * z + a[14] * w;
        out[3] = a[3] * x + a[7] * y + a[11] * z + a[15] * w;
    }

    public void store(FloatBuffer buffer) {
        buffer.put(this.m);
    }

    public void store(float[] out, int offset) {
        System.arraycopy(this.m, 0, out, offset, 16);
    }
}
