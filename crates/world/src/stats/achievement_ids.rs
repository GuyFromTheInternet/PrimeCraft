//! `stats.AchievementIds`: each stat's map id, from b1.7.3's `achievement/map.txt` (Java:
//! `net.minecraft.stats.AchievementIds`).
//!
//! The map ids are what the stats files' checksums are made of, so files move between this game and the Java one
//! only with the same map. `achievement_map.txt` is the game's `/achievement/map.txt`, with Unix line ends: one
//! `id,mapId` line per stat that b1.7.3 had when the file was made. Stats added after it (the pistons' mined stats,
//! and some others) have no line, and Java's `mapId` for them was null.

use std::collections::HashMap;
use std::sync::LazyLock;

static IDS: LazyLock<HashMap<i32, &'static str>> = LazyLock::new(|| {
    include_str!("achievement_map.txt")
        .lines()
        .map(|line| {
            let (id, map_id) = line.split_once(',').expect("an id and a map id");
            (id.parse().expect("a stat id"), map_id.trim_end())
        })
        .collect()
});

/// `AchievementIds.get(id)`: the stat's map id, if the map has one.
pub fn get(id: i32) -> Option<&'static str> {
    IDS.get(&id).copied()
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_map_has_every_line() {
        assert_eq!(super::IDS.len(), 446);
        assert_eq!(super::get(1000), Some("43ddd8b48469d9a8c011718aa846facb"));
        // BigInteger.toString(16) drops leading zeros, so some map ids are 31 digits long.
        assert_eq!(super::get(1004), Some("6d2591e94464b8327afadbdba44978d"));
        assert_eq!(super::get(16777245), None);
    }
}
