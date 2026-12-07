//! The biome source (Java: `net.minecraft.world.level.biome.BiomeSource`): temperature, downfall and biome for every
//! column, from three simplex noise maps seeded by the world seed. Bit-exact to b1.7.3.
//!
//! Java's `BiomeSource` kept its last results in public arrays (`temperatures`, `downfalls`, `biomes`) that callers
//! read after each call, which tied it to one thread (PrimeCraft's Java added `copy()` to give each thread its own).
//! Here the noise is read-only and shared, and results go into a [`BiomeBlock`] the caller owns, one per thread. The
//! values are the same.

use super::{Biome, FixedBiomeSource};
use crate::synth::PerlinSimplexNoise;
use pc_core::JavaRandom;
use pc_core::pos::ChunkPos;

/// One column's biome and climate.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct BiomeSample {
    pub biome: &'static Biome,
    pub temperature: f64,
    pub downfall: f64,
}

/// The results of [`BiomeSource::get_biome_block`]: what Java left in the source's `biomes`, `temperatures` and
/// `downfalls` arrays. Index `x * h + z` for a `w` × `h` block, as in Java.
///
/// Reuse one per thread: each call overwrites it.
#[derive(Clone, Debug, Default)]
pub struct BiomeBlock {
    pub biomes: Vec<&'static Biome>,
    pub temperatures: Vec<f64>,
    pub downfalls: Vec<f64>,
    /// The detail noise (Java's `noises`), kept to save allocating it each time.
    noises: Vec<f64>,
}

impl BiomeBlock {
    pub fn new() -> Self {
        Self::default()
    }
}

/// Sets `v` to exactly `len` values; what they are does not matter, as the noise clears what it fills.
fn sized(v: &mut Vec<f64>, len: usize) -> &mut [f64] {
    v.resize(len, 0.0);
    v
}

#[derive(Clone, Debug)]
enum Inner {
    Noise { temperature_map: PerlinSimplexNoise, downfall_map: PerlinSimplexNoise, noise_map: PerlinSimplexNoise },
    Fixed(FixedBiomeSource),
}

/// `BiomeSource`, or its subclass `FixedBiomeSource`: where the biomes of a dimension come from. Immutable, so one can
/// be shared by every thread.
#[derive(Clone, Debug)]
pub struct BiomeSource {
    inner: Inner,
}

impl BiomeSource {
    /// `new BiomeSource(level)`: the overworld's, from the level's seed.
    pub fn new(seed: i64) -> Self {
        Self {
            inner: Inner::Noise {
                temperature_map: PerlinSimplexNoise::new(&mut JavaRandom::new(seed.wrapping_mul(9871)), 4),
                downfall_map: PerlinSimplexNoise::new(&mut JavaRandom::new(seed.wrapping_mul(39811)), 4),
                noise_map: PerlinSimplexNoise::new(&mut JavaRandom::new(seed.wrapping_mul(543321)), 2),
            },
        }
    }

    /// `new FixedBiomeSource(biome, temperature, downfall)`: one biome and climate everywhere.
    pub fn fixed(biome: &'static Biome, temperature: f64, downfall: f64) -> Self {
        Self { inner: Inner::Fixed(FixedBiomeSource::new(biome, temperature, downfall)) }
    }

    /// The fixed source inside, if this is one.
    pub fn as_fixed(&self) -> Option<&FixedBiomeSource> {
        match &self.inner {
            Inner::Fixed(f) => Some(f),
            Inner::Noise { .. } => None,
        }
    }

    /// `getBiome(ChunkPos)`: the biome at the chunk's lowest corner.
    pub fn get_biome_of_chunk(&self, chunk: ChunkPos) -> &'static Biome {
        self.get_biome(chunk.x << 4, chunk.z << 4)
    }

    /// `getBiome(x, z)`: `getBiomeBlock(x, z, 1, 1)[0]`, without allocating.
    pub fn get_biome(&self, x: i32, z: i32) -> &'static Biome {
        self.sample(x, z).biome
    }

    /// The biome, temperature and downfall of one column: what Java code read from `biomes[0]`, `temperatures[0]`
    /// and `downfalls[0]` after `getBiomeBlock(x, z, 1, 1)` (grass and leaf colours, snow and rain).
    pub fn sample(&self, x: i32, z: i32) -> BiomeSample {
        match &self.inner {
            Inner::Fixed(f) => BiomeSample { biome: f.biome(), temperature: f.temperature(), downfall: f.downfall() },
            Inner::Noise { .. } => {
                let (mut t, mut d, mut n) = ([0.0], [0.0], [0.0]);
                let mut biomes = [&super::PLAINS];
                self.noise_block(&mut t, &mut d, &mut n, &mut biomes, x, z, 1, 1);
                BiomeSample { biome: biomes[0], temperature: t[0], downfall: d[0] }
            }
        }
    }

    /// `getTemperature(x, z)` (PrimeCraft): the raw temperature noise of one column, before the detail noise and the
    /// curve `getBiomeBlock` applies. The sky's colour follows it.
    pub fn get_temperature(&self, x: i32, z: i32) -> f64 {
        match &self.inner {
            Inner::Fixed(f) => f.temperature(),
            Inner::Noise { temperature_map, .. } => {
                let mut t = [0.0];
                temperature_map.get_region(&mut t, x as f64, z as f64, 1, 1, 0.025f32 as f64, 0.025f32 as f64, 0.5);
                t[0]
            }
        }
    }

    /// `getTemperatureBlock(temperatures, x, z, w, h)`: temperatures alone, for a `w` × `h` block. Snow cover after
    /// population reads these.
    pub fn get_temperature_block(&self, temperatures: &mut Vec<f64>, x: i32, z: i32, w: i32, h: i32) {
        let len = (w * h) as usize;
        match &self.inner {
            Inner::Fixed(f) => f.get_temperature_block(temperatures, w, h),
            Inner::Noise { temperature_map, noise_map, .. } => {
                let temperatures = sized(temperatures, len);
                temperature_map.get_region(
                    temperatures,
                    x as f64,
                    z as f64,
                    w,
                    h,
                    0.025f32 as f64,
                    0.025f32 as f64,
                    0.25,
                );
                let mut noises = vec![0.0; len];
                noise_map.get_region(&mut noises, x as f64, z as f64, w, h, 0.25, 0.25, 0.5882352941176471);
                let mut pp = 0;
                for _yy in 0..w {
                    for _xx in 0..h {
                        let noise = noises[pp] * 1.1 + 0.5;
                        let split2 = 0.01;
                        let split1 = 1.0 - split2;
                        let mut temperature = (temperatures[pp] * 0.15 + 0.7) * split1 + noise * split2;
                        temperature = 1.0 - (1.0 - temperature) * (1.0 - temperature);
                        if temperature < 0.0 {
                            temperature = 0.0;
                        }
                        if temperature > 1.0 {
                            temperature = 1.0;
                        }
                        temperatures[pp] = temperature;
                        pp += 1;
                    }
                }
            }
        }
    }

    /// `getBiomeBlock(biomes, x, z, w, h)`: biomes, temperatures and downfalls of a `w` × `h` block into `out`.
    ///
    /// b1.7.3 sizes all three noise maps `w` × `w`, not `w` × `h`. Every caller asks for a square, so it never shows.
    pub fn get_biome_block(&self, out: &mut BiomeBlock, x: i32, z: i32, w: i32, h: i32) {
        match &self.inner {
            Inner::Fixed(f) => f.get_biome_block(out, w, h),
            Inner::Noise { .. } => {
                let len = (w * w) as usize;
                out.biomes.clear();
                out.biomes.resize((w * h) as usize, &super::PLAINS);
                let BiomeBlock { biomes, temperatures, downfalls, noises } = out;
                self.noise_block(
                    sized(temperatures, len),
                    sized(downfalls, len),
                    sized(noises, len),
                    biomes,
                    x,
                    z,
                    w,
                    h,
                );
            }
        }
    }

    /// The body of `getBiomeBlock` for the noise source, on slices the caller sized.
    fn noise_block(
        &self,
        temperatures: &mut [f64],
        downfalls: &mut [f64],
        noises: &mut [f64],
        biomes: &mut [&'static Biome],
        x: i32,
        z: i32,
        w: i32,
        h: i32,
    ) {
        let Inner::Noise { temperature_map, downfall_map, noise_map } = &self.inner else {
            unreachable!("noise_block on a fixed biome source");
        };
        let (xd, zd) = (x as f64, z as f64);
        temperature_map.get_region(temperatures, xd, zd, w, w, 0.025f32 as f64, 0.025f32 as f64, 0.25);
        downfall_map.get_region(downfalls, xd, zd, w, w, 0.05f32 as f64, 0.05f32 as f64, 0.3333333333333333);
        noise_map.get_region(noises, xd, zd, w, w, 0.25, 0.25, 0.5882352941176471);
        let mut pp = 0;
        for _yy in 0..w {
            for _xx in 0..h {
                let noise = noises[pp] * 1.1 + 0.5;
                let mut split2 = 0.01;
                let mut split1 = 1.0 - split2;
                let mut temperature = (temperatures[pp] * 0.15 + 0.7) * split1 + noise * split2;
                split2 = 0.002;
                split1 = 1.0 - split2;
                let mut downfall = (downfalls[pp] * 0.15 + 0.5) * split1 + noise * split2;
                temperature = 1.0 - (1.0 - temperature) * (1.0 - temperature);
                if temperature < 0.0 {
                    temperature = 0.0;
                }
                if downfall < 0.0 {
                    downfall = 0.0;
                }
                if temperature > 1.0 {
                    temperature = 1.0;
                }
                if downfall > 1.0 {
                    downfall = 1.0;
                }
                temperatures[pp] = temperature;
                downfalls[pp] = downfall;
                biomes[pp] = Biome::get_biome(temperature, downfall);
                pp += 1;
            }
        }
    }
}
