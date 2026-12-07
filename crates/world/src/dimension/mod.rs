//! Dimensions (Java: `net.minecraft.world.level.dimension`): the overworld, the Nether, the sky dimension and flat
//! worlds, with their time of day, fog and sunrise colours and brightness ramps. Choosing a dimension's level source
//! is pc-worldgen's (`pc_worldgen::level_source_for`), so this crate never depends on generation.
//!
//! Java's `Dimension` held its level, and its subclasses overrode a few methods. Here a [`Dimension`] is data plus
//! pure functions, its [`DimensionKind`] picks the overrides (`NormalDimension`, `HellDimension`, `SkyDimension`,
//! PrimeCraft's `FlatDimension`), and what needed the level is passed in.
//!
//! Work package WP03 (docs/WORK_PACKAGES.md).

pub mod flat;

pub use flat::{FlatLayers, FlatLayersError};

use crate::biome::{self, BiomeSource};
use crate::ids::block;
use pc_core::Vec3;
use pc_core::mth;
use std::f32::consts::PI as PI_F32;

/// Which dimension, and so which of Java's subclasses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DimensionKind {
    /// `NormalDimension`: the overworld.
    Normal,
    /// `HellDimension`: the Nether.
    Hell,
    /// `SkyDimension`: b1.7.3's unused sky dimension.
    Sky,
    /// PrimeCraft's `FlatDimension`: an overworld of flat layers in one plains biome. It is not stored with the level:
    /// reopened without it, the level generates new chunks as normal terrain.
    Flat(FlatLayers),
}

/// What `isValidSpawn` asks of the level.
pub trait SpawnLevel {
    /// `Level.getTopTile(x, z)`: the id of the block above the first air from the top. It may load or generate the
    /// chunk, so it is called only where Java calls it.
    fn get_top_tile(&mut self, x: i32, z: i32) -> i32;
    /// `Tile.solid[id]`.
    fn is_solid(&self, id: i32) -> bool;
    /// `Tile.tiles[id].material.blocksMotion()`; `id` is a block, never air.
    fn blocks_motion(&self, id: i32) -> bool;
}

/// `Dimension`: a dimension's fixed properties, made once when its level is.
#[derive(Clone, Debug)]
pub struct Dimension {
    pub kind: DimensionKind,
    /// The dimension's biomes. A level source gets a copy of it (`pc_worldgen::level_source_for`).
    pub biome_source: BiomeSource,
    pub foggy: bool,
    pub ultra_warm: bool,
    pub has_ceiling: bool,
    /// Light level (0-15) to brightness.
    pub brightness_ramp: [f32; 16],
    /// `id`: 0 for the overworld and flat worlds, -1 for the Nether, 1 for the sky.
    pub id: i32,
}

/// `updateLightRamp()`, with the ambient light of the dimension.
fn light_ramp(ambient_light: f32) -> [f32; 16] {
    let mut ramp = [0.0; 16];
    for (i, r) in ramp.iter_mut().enumerate() {
        let v = 1.0 - i as f32 / 15.0;
        *r = (1.0 - v) / (v * 3.0 + 1.0) * (1.0 - ambient_light) + ambient_light;
    }
    ramp
}

impl Dimension {
    /// A dimension of `kind` for a level with this seed: Java's constructor, then `init(level)`, which runs the
    /// subclass's `init()` and then `updateLightRamp()`.
    pub fn new(kind: DimensionKind, seed: i64) -> Self {
        let (biome_source, foggy, ultra_warm, has_ceiling, id, ambient) = match &kind {
            DimensionKind::Normal => (BiomeSource::new(seed), false, false, false, 0, 0.05),
            DimensionKind::Hell => (BiomeSource::fixed(&biome::HELL, 1.0, 0.0), true, true, true, -1, 0.1),
            DimensionKind::Sky => (BiomeSource::fixed(&biome::SKY, 0.5, 0.0), false, false, false, 1, 0.05),
            DimensionKind::Flat(_) => (BiomeSource::fixed(&biome::PLAINS, 0.8, 0.4), false, false, false, 0, 0.05),
        };
        Self { kind, biome_source, foggy, ultra_warm, has_ceiling, brightness_ramp: light_ramp(ambient), id }
    }

    /// `Dimension.getNew(id)`: -1 the Nether, 0 the overworld, 1 the sky; `None` for any other id.
    pub fn get_new(id: i32, seed: i64) -> Option<Self> {
        let kind = match id {
            -1 => DimensionKind::Hell,
            0 => DimensionKind::Normal,
            1 => DimensionKind::Sky,
            _ => return None,
        };
        Some(Self::new(kind, seed))
    }

    /// `new FlatDimension(layers)`, made for a level with this seed.
    pub fn flat(layers: &str, seed: i64) -> Result<Self, FlatLayersError> {
        Ok(Self::new(DimensionKind::Flat(FlatLayers::parse(layers)?), seed))
    }

    /// `isValidSpawn(x, z)`: whether a player may first appear in this column. The overworld wants sand on top, the
    /// Nether a solid block other than bedrock, the sky any block that stops movement; a flat world takes anywhere,
    /// without looking at the column.
    pub fn is_valid_spawn(&self, level: &mut impl SpawnLevel, x: i32, z: i32) -> bool {
        match self.kind {
            DimensionKind::Normal => level.get_top_tile(x, z) == block::SAND,
            DimensionKind::Hell => {
                let top_tile = level.get_top_tile(x, z);
                if top_tile == block::UNBREAKABLE || top_tile == 0 { false } else { level.is_solid(top_tile) }
            }
            DimensionKind::Sky => {
                let top_tile = level.get_top_tile(x, z);
                if top_tile == 0 { false } else { level.blocks_motion(top_tile) }
            }
            DimensionKind::Flat(_) => true,
        }
    }

    /// `getTimeOfDay(time, a)`: where the sun is, from 0 (noon) through 0.5 (midnight), at tick `time` plus the
    /// partial tick `a`. The Nether stays at midnight and the sky dimension at noon.
    pub fn get_time_of_day(&self, time: i64, a: f32) -> f32 {
        match self.kind {
            DimensionKind::Hell => 0.5,
            DimensionKind::Sky => 0.0,
            DimensionKind::Normal | DimensionKind::Flat(_) => {
                let day_step = (time % 24000) as i32;
                let mut td = (day_step as f32 + a) / 24000.0 - 0.25;
                if td < 0.0 {
                    td += 1.0;
                }
                if td > 1.0 {
                    td -= 1.0;
                }
                let tdo = td;
                // Java's Math.cos, in double. Checked against the JVM for every tick of the day at a = 0 and a = 1.
                td = 1.0 - (((td as f64 * std::f64::consts::PI).cos() + 1.0) / 2.0) as f32;
                tdo + (td - tdo) / 3.0
            }
        }
    }

    /// `getSunriseColor(td, a)`: the colour and strength of the glow at sunrise and sunset, or `None` when there is
    /// none. Java returned a shared array; this returns a copy.
    pub fn get_sunrise_color(&self, td: f32, _a: f32) -> Option<[f32; 4]> {
        if self.kind == DimensionKind::Sky {
            return None;
        }
        let span = 0.4f32;
        let tt = mth::cos(td * PI_F32 * 2.0) - 0.0;
        let mid = -0.0f32;
        if tt >= mid - span && tt <= mid + span {
            let aa = (tt - mid) / span * 0.5 + 0.5;
            let mut mix = 1.0 - (1.0 - mth::sin(aa * PI_F32)) * 0.99;
            mix *= mix;
            Some([aa * 0.3 + 0.7, aa * aa * 0.7 + 0.2, aa * aa * 0.0 + 0.2, mix])
        } else {
            None
        }
    }

    /// `getFogColor(td, a)`.
    pub fn get_fog_color(&self, td: f32, _a: f32) -> Vec3 {
        let (mut r, mut g, mut b) = match self.kind {
            DimensionKind::Hell => return Vec3::new(0.2f32 as f64, 0.03f32 as f64, 0.03f32 as f64),
            DimensionKind::Sky => {
                let col = 8421536;
                ((col >> 16 & 0xFF) as f32 / 255.0, (col >> 8 & 0xFF) as f32 / 255.0, (col & 0xFF) as f32 / 255.0)
            }
            DimensionKind::Normal | DimensionKind::Flat(_) => (0.7529412f32, 0.84705883f32, 1.0f32),
        };
        let mut br = mth::cos(td * PI_F32 * 2.0) * 2.0 + 0.5;
        if br < 0.0 {
            br = 0.0;
        }
        if br > 1.0 {
            br = 1.0;
        }
        r *= br * 0.94 + 0.06;
        g *= br * 0.94 + 0.06;
        b *= br * 0.91 + 0.09;
        Vec3::new(r as f64, g as f64, b as f64)
    }

    /// `mayRespawn()`: whether a player who dies here comes back here. Not in the Nether.
    pub fn may_respawn(&self) -> bool {
        self.kind != DimensionKind::Hell
    }

    /// `getCloudHeight()`.
    pub fn get_cloud_height(&self) -> f32 {
        if self.kind == DimensionKind::Sky { 8.0 } else { 108.0 }
    }

    /// `hasLowerSky()`: whether the sky has a dark half below the horizon.
    pub fn has_lower_sky(&self) -> bool {
        self.kind != DimensionKind::Sky
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Column(i32);

    impl SpawnLevel for Column {
        fn get_top_tile(&mut self, _x: i32, _z: i32) -> i32 {
            assert!(self.0 >= 0, "the flat dimension must not look at the column");
            self.0
        }
        fn is_solid(&self, id: i32) -> bool {
            id == block::HELL_ROCK
        }
        fn blocks_motion(&self, id: i32) -> bool {
            id != block::TORCH
        }
    }

    #[test]
    fn spawn_rules() {
        let normal = Dimension::new(DimensionKind::Normal, 1);
        assert!(normal.is_valid_spawn(&mut Column(block::SAND), 0, 0));
        assert!(!normal.is_valid_spawn(&mut Column(block::GRASS), 0, 0));
        let hell = Dimension::new(DimensionKind::Hell, 1);
        assert!(hell.is_valid_spawn(&mut Column(block::HELL_ROCK), 0, 0));
        assert!(!hell.is_valid_spawn(&mut Column(block::UNBREAKABLE), 0, 0));
        assert!(!hell.is_valid_spawn(&mut Column(0), 0, 0));
        let sky = Dimension::new(DimensionKind::Sky, 1);
        assert!(sky.is_valid_spawn(&mut Column(block::GRASS), 0, 0));
        assert!(!sky.is_valid_spawn(&mut Column(block::TORCH), 0, 0));
        let flat = Dimension::flat(flat::DEFAULT_LAYERS, 1).unwrap();
        assert!(flat.is_valid_spawn(&mut Column(-1), 0, 0));
    }

    #[test]
    fn get_new() {
        assert_eq!(Dimension::get_new(-1, 0).unwrap().id, -1);
        assert_eq!(Dimension::get_new(1, 0).unwrap().kind, DimensionKind::Sky);
        assert!(Dimension::get_new(2, 0).is_none());
        assert!(!Dimension::get_new(-1, 0).unwrap().may_respawn());
    }
}
