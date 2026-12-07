//! What the level reads and changes of its save data while running.
//!
//! [`LevelInfo`] is the running part of `LevelData` (seed, clock, spawn, weather). pc_storage's `LevelData` (WP01)
//! fills it on load and reads it back on save (WP10), since this crate cannot depend on storage.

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
