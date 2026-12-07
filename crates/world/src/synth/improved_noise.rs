//! One octave of Perlin's improved noise (Java: `net.minecraft.world.level.levelgen.synth.ImprovedNoise`), bit-exact.

use pc_core::JavaRandom;

/// One octave of 3D gradient noise: a shuffled permutation table and a random offset.
///
/// The table holds 0..=255 twice, so it is kept in bytes: the same values as Java's `int[512]`, in an eighth of the
/// cache.
#[derive(Clone, Debug)]
pub struct ImprovedNoise {
    p: [u8; 512],
    pub xo: f64,
    pub yo: f64,
    pub zo: f64,
}

/// `x2 * x2 * x2 * (x2 * (x2 * 6.0 - 15.0) + 10.0)`: Perlin's fade curve, in Java's order of operations.
#[inline(always)]
fn fade(t: f64) -> f64 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

/// `(int) v`, then one less if that rounded up: the floor, as the Java writes it. The decrement wraps, as Java's does,
/// where the cast saturated at `i32::MIN`.
#[inline(always)]
fn floor_int(v: f64) -> i32 {
    let f = v as i32;
    if v < f as f64 { f.wrapping_sub(1) } else { f }
}

impl ImprovedNoise {
    /// `new ImprovedNoise(random)`: three offsets, then a Fisher-Yates shuffle of 0..=255, all from `random`.
    pub fn new(random: &mut JavaRandom) -> Self {
        let xo = random.next_double() * 256.0;
        let yo = random.next_double() * 256.0;
        let zo = random.next_double() * 256.0;
        let mut p = [0i32; 512];
        for (i, v) in p.iter_mut().take(256).enumerate() {
            *v = i as i32;
        }
        for j in 0..256 {
            let j2 = (random.next_int_bounded(256 - j as i32) + j as i32) as usize;
            p.swap(j, j2);
            p[j + 256] = p[j];
        }
        Self { p: p.map(|v| v as u8), xo, yo, zo }
    }

    #[inline(always)]
    fn p(&self, i: i32) -> i32 {
        self.p[i as usize] as i32
    }

    /// `noise(x, y, z)`: one sample.
    pub fn noise(&self, x: f64, y: f64, z: f64) -> f64 {
        let mut x2 = x + self.xo;
        let mut y2 = y + self.yo;
        let mut z2 = z + self.zo;
        let xf = floor_int(x2);
        let yf = floor_int(y2);
        let zf = floor_int(z2);
        let xi = xf & 0xFF;
        let yi = yf & 0xFF;
        let zi = zf & 0xFF;
        x2 -= xf as f64;
        y2 -= yf as f64;
        z2 -= zf as f64;
        let u = fade(x2);
        let v = fade(y2);
        let w = fade(z2);
        let a = self.p(xi) + yi;
        let aa = self.p(a) + zi;
        let ab = self.p(a + 1) + zi;
        let b = self.p(xi + 1) + yi;
        let ba = self.p(b) + zi;
        let bb = self.p(b + 1) + zi;
        Self::lerp(
            w,
            Self::lerp(
                v,
                Self::lerp(u, Self::grad(self.p(aa), x2, y2, z2), Self::grad(self.p(ba), x2 - 1.0, y2, z2)),
                Self::lerp(u, Self::grad(self.p(ab), x2, y2 - 1.0, z2), Self::grad(self.p(bb), x2 - 1.0, y2 - 1.0, z2)),
            ),
            Self::lerp(
                v,
                Self::lerp(
                    u,
                    Self::grad(self.p(aa + 1), x2, y2, z2 - 1.0),
                    Self::grad(self.p(ba + 1), x2 - 1.0, y2, z2 - 1.0),
                ),
                Self::lerp(
                    u,
                    Self::grad(self.p(ab + 1), x2, y2 - 1.0, z2 - 1.0),
                    Self::grad(self.p(bb + 1), x2 - 1.0, y2 - 1.0, z2 - 1.0),
                ),
            ),
        )
    }

    /// `lerp(t, a, b)`.
    #[inline(always)]
    pub fn lerp(t: f64, a: f64, b: f64) -> f64 {
        a + t * (b - a)
    }

    /// `grad2(hash, x, z)`: the gradient in the y = 0 plane, used for one corner of the 2D path.
    #[inline(always)]
    pub fn grad2(hash: i32, x: f64, z: f64) -> f64 {
        let h = hash & 15;
        // An int, 1 or 0, times x: `0 * -x` is `-0.0`, as in Java.
        let u = (1 - ((h & 8) >> 3)) as f64 * x;
        let v = if h < 4 {
            0.0
        } else if h != 12 && h != 14 {
            z
        } else {
            x
        };
        (if h & 1 == 0 { u } else { -u }) + (if h & 2 == 0 { v } else { -v })
    }

    /// `grad(hash, x, y, z)`.
    #[inline(always)]
    pub fn grad(hash: i32, x: f64, y: f64, z: f64) -> f64 {
        let h = hash & 15;
        let u = if h < 8 { x } else { y };
        let v = if h < 4 {
            y
        } else if h != 12 && h != 14 {
            z
        } else {
            x
        };
        (if h & 1 == 0 { u } else { -u }) + (if h & 2 == 0 { v } else { -v })
    }

    /// `getValue(x, y)`: a sample in the z = 0 plane.
    pub fn get_value(&self, x: f64, y: f64) -> f64 {
        self.noise(x, y, 0.0)
    }

    /// `add(buffer, x, y, z, xSize, ySize, zSize, xs, ys, zs, pow)`: adds `noise / pow` over a grid to `buffer`, which
    /// is laid out x, then z, then y (y fastest).
    ///
    /// With `y_size == 1` it takes b1.7.3's 2D path, which ignores `y` and mixes `grad2` into one corner.
    ///
    /// In the 3D path the four x/z edges are recomputed only when the y cell changes, using the `y2` of the first
    /// sample in that cell. Later samples in the same cell reuse those edges, computed with a stale `y2`. This is
    /// b1.7.3's behaviour, and the terrain depends on it: kept.
    pub fn add(
        &self,
        buffer: &mut [f64],
        x: f64,
        y: f64,
        z: f64,
        x_size: i32,
        y_size: i32,
        z_size: i32,
        xs: f64,
        ys: f64,
        zs: f64,
        pow: f64,
    ) {
        if y_size == 1 {
            let mut pp = 0usize;
            let scale = 1.0 / pow;
            for xx in 0..x_size {
                let mut x2 = (x + xx as f64) * xs + self.xo;
                let xf = floor_int(x2);
                let xi = xf & 0xFF;
                x2 -= xf as f64;
                let t = fade(x2);
                for zz in 0..z_size {
                    let mut z2 = (z + zz as f64) * zs + self.zo;
                    let zf = floor_int(z2);
                    let zi = zf & 0xFF;
                    z2 -= zf as f64;
                    let w = fade(z2);
                    let a = self.p(xi);
                    let aa = self.p(a) + zi;
                    let b = self.p(xi + 1);
                    let ba = self.p(b) + zi;
                    let vv0 = Self::lerp(t, Self::grad2(self.p(aa), x2, z2), Self::grad(self.p(ba), x2 - 1.0, 0.0, z2));
                    let vv2 = Self::lerp(
                        t,
                        Self::grad(self.p(aa + 1), x2, 0.0, z2 - 1.0),
                        Self::grad(self.p(ba + 1), x2 - 1.0, 0.0, z2 - 1.0),
                    );
                    let val = Self::lerp(w, vv0, vv2);
                    buffer[pp] += val * scale;
                    pp += 1;
                }
            }
        } else {
            let mut pp = 0usize;
            let scale = 1.0 / pow;
            let mut y_old = -1;
            let (mut a, mut b, mut a2, mut b2) = (0.0, 0.0, 0.0, 0.0);
            for i in 0..x_size {
                let mut x2 = (x + i as f64) * xs + self.xo;
                let xf = floor_int(x2);
                let xi = xf & 0xFF;
                x2 -= xf as f64;
                let u = fade(x2);
                for j in 0..z_size {
                    let mut z2 = (z + j as f64) * zs + self.zo;
                    let zf = floor_int(z2);
                    let zi = zf & 0xFF;
                    z2 -= zf as f64;
                    let t = fade(z2);
                    for yy in 0..y_size {
                        let mut y2 = (y + yy as f64) * ys + self.yo;
                        let yf = floor_int(y2);
                        let yi = yf & 0xFF;
                        y2 -= yf as f64;
                        let v = fade(y2);
                        if yy == 0 || yi != y_old {
                            y_old = yi;
                            let ca = self.p(xi) + yi;
                            let caa = self.p(ca) + zi;
                            let cab = self.p(ca + 1) + zi;
                            let cb = self.p(xi + 1) + yi;
                            let cba = self.p(cb) + zi;
                            let cbb = self.p(cb + 1) + zi;
                            a = Self::lerp(
                                u,
                                Self::grad(self.p(caa), x2, y2, z2),
                                Self::grad(self.p(cba), x2 - 1.0, y2, z2),
                            );
                            b = Self::lerp(
                                u,
                                Self::grad(self.p(cab), x2, y2 - 1.0, z2),
                                Self::grad(self.p(cbb), x2 - 1.0, y2 - 1.0, z2),
                            );
                            a2 = Self::lerp(
                                u,
                                Self::grad(self.p(caa + 1), x2, y2, z2 - 1.0),
                                Self::grad(self.p(cba + 1), x2 - 1.0, y2, z2 - 1.0),
                            );
                            b2 = Self::lerp(
                                u,
                                Self::grad(self.p(cab + 1), x2, y2 - 1.0, z2 - 1.0),
                                Self::grad(self.p(cbb + 1), x2 - 1.0, y2 - 1.0, z2 - 1.0),
                            );
                        }
                        let v0 = Self::lerp(v, a, b);
                        let v1 = Self::lerp(v, a2, b2);
                        let val = Self::lerp(t, v0, v1);
                        buffer[pp] += val * scale;
                        pp += 1;
                    }
                }
            }
        }
    }
}
