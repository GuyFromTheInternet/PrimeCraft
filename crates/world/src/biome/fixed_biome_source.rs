//! One biome and one climate everywhere (Java: `net.minecraft.world.level.biome.FixedBiomeSource`): the Nether's, the
//! sky dimension's and flat worlds'. Reached through [`super::BiomeSource::fixed`].

use super::{Biome, BiomeBlock};

/// `FixedBiomeSource`.
#[derive(Clone, Debug)]
pub struct FixedBiomeSource {
    biome: &'static Biome,
    temperature: f64,
    downfall: f64,
}

impl FixedBiomeSource {
    pub fn new(biome: &'static Biome, temperature: f64, downfall: f64) -> Self {
        Self { biome, temperature, downfall }
    }

    pub fn biome(&self) -> &'static Biome {
        self.biome
    }

    pub fn temperature(&self) -> f64 {
        self.temperature
    }

    pub fn downfall(&self) -> f64 {
        self.downfall
    }

    /// `getTemperatureBlock`: the temperature, `w * h` times.
    pub fn get_temperature_block(&self, temperatures: &mut Vec<f64>, w: i32, h: i32) {
        temperatures.clear();
        temperatures.resize((w * h) as usize, self.temperature);
    }

    /// `getBiomeBlock`: the biome, temperature and downfall, `w * h` times each.
    pub fn get_biome_block(&self, out: &mut BiomeBlock, w: i32, h: i32) {
        let len = (w * h) as usize;
        out.biomes.clear();
        out.biomes.resize(len, self.biome);
        out.temperatures.clear();
        out.temperatures.resize(len, self.temperature);
        out.downfalls.clear();
        out.downfalls.resize(len, self.downfall);
    }
}
