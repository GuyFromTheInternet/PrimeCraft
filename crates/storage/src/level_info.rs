//! A level's running state to and from its saved `LevelData`. Not a Java class: b1.7.3's `Level` held the
//! `LevelData` itself and read and wrote its fields while running; here the level holds a [`LevelInfo`] (pc-world
//! cannot know storage), filled from `LevelData` on load and copied back before `level.dat` is written.
//!
//! What only the storage keeps stays in `LevelData`: the size on disk, when the world was last played, the player tag
//! it was loaded with, the storage version.

use crate::level_data::LevelData;
use pc_world::level::LevelInfo;

/// The running part of `data`.
pub fn level_info(data: &LevelData) -> LevelInfo {
    LevelInfo {
        seed: data.get_seed(),
        time: data.get_time(),
        x_spawn: data.get_x_spawn(),
        y_spawn: data.get_y_spawn(),
        z_spawn: data.get_z_spawn(),
        level_name: data.get_level_name().to_owned(),
        raining: data.is_raining(),
        rain_time: data.get_rain_time(),
        thundering: data.is_thundering(),
        thunder_time: data.get_thunder_time(),
    }
}

/// Copies the level's running state into `data`, before it is saved. The seed is the one `data` was made or read
/// with: a level's seed never changes.
pub fn store_level_info(data: &mut LevelData, info: &LevelInfo) {
    debug_assert_eq!(data.get_seed(), info.seed, "a level's seed never changes");
    data.set_time(info.time);
    data.set_spawn(info.x_spawn, info.y_spawn, info.z_spawn);
    data.set_level_name(info.level_name.clone());
    data.set_raining(info.raining);
    data.set_rain_time(info.rain_time);
    data.set_thundering(info.thundering);
    data.set_thunder_time(info.thunder_time);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        let mut data = LevelData::new(-42, "world");
        let mut info = level_info(&data);
        assert_eq!(info, LevelInfo::new(-42, "world"));
        info.time = 123_456;
        (info.x_spawn, info.y_spawn, info.z_spawn) = (8, 64, -8);
        info.level_name = "renamed".into();
        info.raining = true;
        info.rain_time = 77;
        info.thundering = true;
        info.thunder_time = 99;
        store_level_info(&mut data, &info);
        assert_eq!(level_info(&data), info);
    }
}
