//! One octave of 2D simplex noise (Java: `net.minecraft.world.level.levelgen.synth.SimplexNoise`), bit-exact. The
//! biome source's temperature, downfall and detail maps are made of it.

use pc_core::JavaRandom;

const GRAD3: [[i32; 3]; 12] = [
    [1, 1, 0],
    [-1, 1, 0],
    [1, -1, 0],
    [-1, -1, 0],
    [1, 0, 1],
    [-1, 0, 1],
    [1, 0, -1],
    [-1, 0, -1],
    [0, 1, 1],
    [0, -1, 1],
    [0, 1, -1],
    [0, -1, -1],
];

/// `0.5 * (Math.sqrt(3.0) - 1.0)`. `sqrt` is correctly rounded in both languages, so this is Java's value.
#[inline(always)]
fn f2() -> f64 {
    0.5 * (3.0f64.sqrt() - 1.0)
}

/// `(3.0 - Math.sqrt(3.0)) / 6.0`.
#[inline(always)]
fn g2() -> f64 {
    (3.0 - 3.0f64.sqrt()) / 6.0
}

/// `fastfloor(x)`. b1.7.3's version is one too low for zero and for negative whole numbers (it gives -1 for 0.0):
/// kept, as the biome maps depend on it.
#[inline(always)]
fn fastfloor(x: f64) -> i32 {
    if x > 0.0 { x as i32 } else { (x as i32).wrapping_sub(1) }
}

#[inline(always)]
fn dot(g: &[i32; 3], x: f64, y: f64) -> f64 {
    g[0] as f64 * x + g[1] as f64 * y
}

/// One octave of 2D simplex noise: a shuffled permutation table and a random offset.
#[derive(Clone, Debug)]
pub struct SimplexNoise {
    p: [u8; 512],
    pub xo: f64,
    pub yo: f64,
    pub zo: f64,
}

impl SimplexNoise {
    /// `new SimplexNoise(random)`: three offsets and a shuffle, drawn as [`super::ImprovedNoise::new`] draws them.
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

    /// `add(buffer, x, y, xSize, ySize, xs, ys, pow)`: adds `70 * noise * pow` over a grid to `buffer`, laid out x,
    /// then y (y fastest).
    pub fn add(&self, buffer: &mut [f64], x: f64, y: f64, x_size: i32, y_size: i32, xs: f64, ys: f64, pow: f64) {
        let f2 = f2();
        let g2 = g2();
        let mut pp = 0usize;
        for i in 0..x_size {
            let xx = (x + i as f64) * xs + self.xo;
            for j in 0..y_size {
                let yy = (y + j as f64) * ys + self.yo;
                let s = (xx + yy) * f2;
                let xf = fastfloor(xx + s);
                let yf = fastfloor(yy + s);
                let t = xf.wrapping_add(yf) as f64 * g2;
                let xo = xf as f64 - t;
                let yo = yf as f64 - t;
                let x0 = xx - xo;
                let y0 = yy - yo;
                let (i1, j1) = if x0 > y0 { (1, 0) } else { (0, 1) };
                let x1 = x0 - i1 as f64 + g2;
                let y1 = y0 - j1 as f64 + g2;
                let x2 = x0 - 1.0 + 2.0 * g2;
                let y2 = y0 - 1.0 + 2.0 * g2;
                let xi = xf & 0xFF;
                let yi = yf & 0xFF;
                let gi0 = self.p(xi + self.p(yi)) % 12;
                let gi1 = self.p(xi + i1 + self.p(yi + j1)) % 12;
                let gi2 = self.p(xi + 1 + self.p(yi + 1)) % 12;
                let mut t0 = 0.5 - x0 * x0 - y0 * y0;
                let n0 = if t0 < 0.0 {
                    0.0
                } else {
                    t0 *= t0;
                    t0 * t0 * dot(&GRAD3[gi0 as usize], x0, y0)
                };
                let mut t1 = 0.5 - x1 * x1 - y1 * y1;
                let n1 = if t1 < 0.0 {
                    0.0
                } else {
                    t1 *= t1;
                    t1 * t1 * dot(&GRAD3[gi1 as usize], x1, y1)
                };
                let mut t2 = 0.5 - x2 * x2 - y2 * y2;
                let n2 = if t2 < 0.0 {
                    0.0
                } else {
                    t2 *= t2;
                    t2 * t2 * dot(&GRAD3[gi2 as usize], x2, y2)
                };
                buffer[pp] += 70.0 * (n0 + n1 + n2) * pow;
                pp += 1;
            }
        }
    }
}
