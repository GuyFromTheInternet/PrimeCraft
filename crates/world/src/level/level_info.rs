//! What the level reads and changes of its save data and its dimension while running.
//!
//! [`LevelInfo`] is the running part of `LevelData` (seed, clock, spawn, weather); pc_storage's `LevelData` (WP01,
//! WP10) fills it on load and reads it back on save, since this crate cannot depend on storage. [`DimensionInfo`] is
//! the part of `Dimension` the level's block code reads; WP03 builds it from its `Dimension`, which also gives the
//! biome source and the time of day.

/// The running part of `LevelData`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LevelInfo {
    pub seed: i64,
    /// The clock, in ticks.
    pub time: i64,
    pub x_spawn: i32,
    pub y_spawn: i32,
    pub z_spawn: i32,
    pub level_name: String,
    pub raining: bool,
    pub rain_time: i32,
    pub thundering: bool,
    pub thunder_time: i32,
}

impl LevelInfo {
    /// `new LevelData(seed, levelName)`.
    pub fn new(seed: i64, level_name: &str) -> Self {
        LevelInfo { seed, level_name: level_name.to_owned(), ..Default::default() }
    }
}

/// The part of `Dimension` that block code and the level read.
#[derive(Clone, Debug, PartialEq)]
pub struct DimensionInfo {
    /// 0 the overworld (and flat worlds), -1 the Nether, 1 the sky dimension.
    pub id: i32,
    /// Lava flows further and water boils (the Nether).
    pub ultra_warm: bool,
    /// No sky: sky light is never worked out.
    pub has_ceiling: bool,
    /// The brightness of each light level, 0-15.
    pub brightness_ramp: [f32; 16],
}

impl DimensionInfo {
    /// `Dimension.updateLightRamp` with an ambient light.
    pub fn light_ramp(ambient_light: f32) -> [f32; 16] {
        let mut ramp = [0.0f32; 16];
        for (i, r) in ramp.iter_mut().enumerate() {
            let v = 1.0f32 - i as f32 / 15.0f32;
            *r = (1.0f32 - v) / (v * 3.0f32 + 1.0f32) * (1.0f32 - ambient_light) + ambient_light;
        }
        ramp
    }

    /// The overworld: `NormalDimension`.
    pub fn overworld() -> Self {
        DimensionInfo { id: 0, ultra_warm: false, has_ceiling: false, brightness_ramp: Self::light_ramp(0.05) }
    }

    /// The Nether: `HellDimension`, with a brighter ramp.
    pub fn nether() -> Self {
        DimensionInfo { id: -1, ultra_warm: true, has_ceiling: true, brightness_ramp: Self::light_ramp(0.1) }
    }
}
