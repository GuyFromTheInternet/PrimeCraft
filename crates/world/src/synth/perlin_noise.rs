//! Octaves of improved noise summed (Java: `net.minecraft.world.level.levelgen.synth.PerlinNoise`), bit-exact.

use super::ImprovedNoise;
use pc_core::JavaRandom;

/// Several octaves of [`ImprovedNoise`], each at half the frequency of the one before it.
#[derive(Clone, Debug)]
pub struct PerlinNoise {
    noise_levels: Box<[ImprovedNoise]>,
}

impl PerlinNoise {
    /// `new PerlinNoise(random, levels)`: the octaves are made in order, each drawing from `random`.
    pub fn new(random: &mut JavaRandom, levels: i32) -> Self {
        Self { noise_levels: (0..levels).map(|_| ImprovedNoise::new(random)).collect() }
    }

    /// The number of octaves (Java's `levels`).
    pub fn levels(&self) -> i32 {
        self.noise_levels.len() as i32
    }

    /// `getValue(x, y)`: one sample in the z = 0 plane.
    pub fn get_value(&self, x: f64, y: f64) -> f64 {
        let mut value = 0.0;
        let mut pow = 1.0;
        for level in self.noise_levels.iter() {
            value += level.get_value(x * pow, y * pow) / pow;
            pow /= 2.0;
        }
        value
    }

    /// `getRegion(buffer, x, y, z, xSize, ySize, zSize, xScale, yScale, zScale)`: noise over a grid, laid out x, then
    /// z, then y (y fastest). The whole of `buffer` is cleared first, as Java clears the array it is given; it must
    /// hold at least `x_size * y_size * z_size` values.
    pub fn get_region(
        &self,
        buffer: &mut [f64],
        x: f64,
        y: f64,
        z: f64,
        x_size: i32,
        y_size: i32,
        z_size: i32,
        x_scale: f64,
        y_scale: f64,
        z_scale: f64,
    ) {
        buffer.fill(0.0);
        let mut pow = 1.0;
        for level in self.noise_levels.iter() {
            level.add(buffer, x, y, z, x_size, y_size, z_size, x_scale * pow, y_scale * pow, z_scale * pow, pow);
            pow /= 2.0;
        }
    }

    /// `getRegion(sr, x, z, xSize, zSize, xScale, zScale, pow)`: the 2D form. b1.7.3 ignores `pow` and samples at
    /// y = 10 with a y scale of 1, which the 2D path then ignores too.
    pub fn get_region_2d(
        &self,
        sr: &mut [f64],
        x: i32,
        z: i32,
        x_size: i32,
        z_size: i32,
        x_scale: f64,
        z_scale: f64,
        _pow: f64,
    ) {
        self.get_region(sr, x as f64, 10.0, z as f64, x_size, 1, z_size, x_scale, 1.0, z_scale);
    }
}
