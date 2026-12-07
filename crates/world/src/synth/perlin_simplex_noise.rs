//! Octaves of simplex noise summed (Java: `net.minecraft.world.level.levelgen.synth.PerlinSimplexNoise`), bit-exact.

use super::SimplexNoise;
use pc_core::JavaRandom;

/// Several octaves of [`SimplexNoise`], with a chosen change of frequency and amplitude from one to the next.
#[derive(Clone, Debug)]
pub struct PerlinSimplexNoise {
    noise_levels: Box<[SimplexNoise]>,
}

impl PerlinSimplexNoise {
    /// `new PerlinSimplexNoise(random, levels)`.
    pub fn new(random: &mut JavaRandom, levels: i32) -> Self {
        Self { noise_levels: (0..levels).map(|_| SimplexNoise::new(random)).collect() }
    }

    /// The number of octaves (Java's `levels`).
    pub fn levels(&self) -> i32 {
        self.noise_levels.len() as i32
    }

    /// `getRegion(sr, x, y, xSize, zSize, xScale, zScale, freqMul)`: [`Self::get_region_amp`] with each octave half
    /// as strong as the one before.
    pub fn get_region(
        &self,
        sr: &mut [f64],
        x: f64,
        y: f64,
        x_size: i32,
        z_size: i32,
        x_scale: f64,
        z_scale: f64,
        freq_mul: f64,
    ) {
        self.get_region_amp(sr, x, y, x_size, z_size, x_scale, z_scale, freq_mul, 0.5);
    }

    /// `getRegion(buffer, x, y, ySize, zSize, xScale, yScale, freqMul, ampMul)`: noise over a `y_size` by `z_size`
    /// grid (Java's names: the first runs along x, the second along y), the second fastest. The whole of `buffer` is
    /// cleared first; it must hold at least `y_size * z_size` values.
    pub fn get_region_amp(
        &self,
        buffer: &mut [f64],
        x: f64,
        y: f64,
        y_size: i32,
        z_size: i32,
        x_scale: f64,
        y_scale: f64,
        freq_mul: f64,
        amp_mul: f64,
    ) {
        let x_scale = x_scale / 1.5;
        let y_scale = y_scale / 1.5;
        buffer.fill(0.0);
        let mut amp = 1.0;
        let mut pow = 1.0;
        for level in self.noise_levels.iter() {
            level.add(buffer, x, y, y_size, z_size, x_scale * pow, y_scale * pow, 0.55 / amp);
            pow *= freq_mul;
            amp *= amp_mul;
        }
    }
}
