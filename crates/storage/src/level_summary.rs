//! One world in the world list (Java: `world.level.storage.LevelSummary`).

use std::cmp::Ordering;

/// `LevelSummary`: what the world selection screen shows of a save.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LevelSummary {
    /// The folder name.
    pub id: String,
    /// The world's name: `LevelName`, or the folder name where that is empty.
    pub name: String,
    pub last_played: i64,
    pub size_on_disk: i64,
    /// Whether it is in another storage format and must be converted before it is played.
    pub requires_conversion: bool,
}

impl LevelSummary {
    pub fn new(id: &str, name: &str, last_played: i64, size_on_disk: i64, requires_conversion: bool) -> Self {
        LevelSummary { id: id.into(), name: name.into(), last_played, size_on_disk, requires_conversion }
    }

    /// `compareTo`: the most recently played first, then by id as `String.compareTo` orders it.
    pub fn compare_to(&self, that: &LevelSummary) -> Ordering {
        that.last_played.cmp(&self.last_played).then_with(|| pc_nbt::java_hash_map::compare_keys(&self.id, &that.id))
    }

    /// `Collections.sort(list)`: a stable sort by [`LevelSummary::compare_to`].
    pub fn sort(list: &mut [LevelSummary]) {
        list.sort_by(LevelSummary::compare_to);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn most_recent_first_then_by_id() {
        let mut list = vec![
            LevelSummary::new("b", "", 5, 0, false),
            LevelSummary::new("a", "", 5, 0, false),
            LevelSummary::new("old", "", 1, 0, false),
            LevelSummary::new("new", "", 9, 0, false),
            // U+FF21 sorts after U+10000 as UTF-16, before it as UTF-8 or chars.
            LevelSummary::new("\u{10000}", "", 3, 0, false),
            LevelSummary::new("\u{ff21}", "", 3, 0, false),
        ];
        LevelSummary::sort(&mut list);
        let ids: Vec<&str> = list.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["new", "a", "b", "\u{10000}", "\u{ff21}", "old"]);
    }
}
