//! The stats as play keeps them (Java: `Minecraft.stats` and what `Minecraft`, `LocalPlayer` and `ClientConnection`
//! did with it): the player's [`PlayerStats`], and the achievements for the popup to show.
//!
//! [`crate::game::play::Play`] holds one. The client's player hands its awards to play as events, the connection hands
//! over `IncreaseStat`, and play calls [`PlayStats::tick`] and [`PlayStats::save_now`] where `Minecraft` called
//! `stats.tick()` and `stats.saveNow()`.

use super::player_stats::PlayerStats;
use pc_world::stats::achievements::OPEN_INVENTORY;
use pc_world::stats::stats::{CREATE_WORLD, JOIN_MULTIPLAYER, LOAD_WORLD, START_GAME};
use pc_world::stats::{PlayerStat, Stat, stats};
use std::collections::VecDeque;
use std::path::Path;

/// See the module docs.
#[derive(Default)]
pub struct PlayStats {
    /// `Minecraft.stats`: `None` until the game has a folder to keep them in (never in tests that do not give one).
    pub player_stats: Option<PlayerStats>,
    /// The achievements just unlocked, oldest first (`AchievementPopup.popup`). WP19: the popup takes them from here
    /// and shows "Achievement get!" over each one's name.
    pub unlocked: VecDeque<&'static Stat>,
    /// "Taking Inventory" while it is not taken (`LocalPlayer.aiStep`'s `popupDescription`). WP19: the popup shows its
    /// name over its description, and stays open, while this is set.
    pub hint: Option<&'static Stat>,
    /// Whether the singleplayer world being opened is new (`level.isNew`): it has no `level.dat` yet.
    pub new_world: bool,
}

impl PlayStats {
    /// `new PlayerStats(user, workDir)`, as `Minecraft`'s constructor made them, and whether the singleplayer world
    /// `world` (a folder under `saves/`) is new.
    pub fn open(&mut self, game_dir: &Path, user_name: &str, world: &str) {
        self.new_world = !game_dir.join("saves").join(world).join("level.dat").exists();
        self.player_stats = Some(PlayerStats::new(user_name, game_dir));
    }

    /// `stats.tick()`, each client tick.
    pub fn tick(&mut self) {
        if let Some(s) = &mut self.player_stats {
            s.tick();
        }
    }

    /// `stats.saveNow()` (with `beforeSave()`, which did nothing): on a change of screen or level, and when the game
    /// stops.
    pub fn save_now(&mut self) {
        if let Some(s) = &mut self.player_stats {
            s.save_now();
        }
    }

    /// The client's own player's `awardStat`: counted if the client counts it, and an achievement it unlocks queued
    /// for the popup.
    pub fn award_from_player(&mut self, stat: PlayerStat, count: i32) {
        let unlocked = self.player_stats.as_mut().and_then(|s| s.award_from_player(stat, count));
        self.unlocked(unlocked);
    }

    /// An `IncreaseStat` from the server (`awardServerStat(Stats.getStat(stat), amount)`).
    pub fn award_from_server(&mut self, stat: i32, amount: i32) {
        let unlocked = self.player_stats.as_mut().and_then(|s| s.award_from_server(stat, amount));
        self.unlocked(unlocked);
    }

    fn unlocked(&mut self, achievement: Option<&'static Stat>) {
        if let Some(a) = achievement {
            if a.id == OPEN_INVENTORY {
                self.hint = None;
            }
            self.unlocked.push_back(a);
        }
    }

    /// The session's stats as the client joins its server. b1.7.3's singleplayer counted the world it opened
    /// (`selectLevel`: made or loaded, then a game started); its multiplayer counted the join (`handleLogin`). Here
    /// singleplayer joins its own server, and counts what singleplayer did.
    pub fn joined(&mut self, singleplayer: bool) {
        let Some(s) = &mut self.player_stats else { return };
        let all = stats();
        let mut award = |id| {
            if let Some(stat) = all.get_stat(id) {
                s.award(stat, 1);
            }
        };
        if singleplayer {
            award(if self.new_world { CREATE_WORLD } else { LOAD_WORLD });
            award(START_GAME);
        } else {
            award(JOIN_MULTIPLAYER);
        }
    }

    /// `LocalPlayer.aiStep`: while "Taking Inventory" is not taken, the popup shows how to open the inventory.
    pub fn inventory_hint(&mut self) {
        let Some(s) = &self.player_stats else { return };
        let taking_inventory = stats().get_stat(OPEN_INVENTORY);
        self.hint = taking_inventory.filter(|a| !s.has_achievement(a));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pc_world::stats::stats::DROP;

    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("pc_client_play_stats_{}_{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn singleplayer_counts_the_world_and_multiplayer_the_join() {
        let dir = folder("session");
        let mut play = PlayStats::default();
        play.open(&dir, "Steve", "World1");
        assert!(play.new_world);
        play.joined(true);
        play.joined(false);
        let s = play.player_stats.as_ref().unwrap();
        let value = |id| s.get_value(stats().get_stat(id).unwrap());
        assert_eq!((value(CREATE_WORLD), value(LOAD_WORLD), value(START_GAME), value(JOIN_MULTIPLAYER)), (1, 0, 1, 1));
        drop(play);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn taking_inventory_clears_the_hint_and_pops_up() {
        let dir = folder("hint");
        let mut play = PlayStats::default();
        play.open(&dir, "Steve", "World1");
        play.inventory_hint();
        assert_eq!(play.hint.map(|a| a.id), Some(OPEN_INVENTORY));
        play.award_from_player(PlayerStat::OpenInventory, 1);
        assert_eq!(play.hint, None);
        assert_eq!(play.unlocked.iter().map(|a| a.id).collect::<Vec<_>>(), [OPEN_INVENTORY]);
        play.inventory_hint();
        assert_eq!(play.hint, None);
        // The server counts the drops; the client's own are passed over.
        play.award_from_player(PlayerStat::Drop, 1);
        play.award_from_server(DROP, 2);
        assert_eq!(play.player_stats.as_ref().unwrap().get_value(stats().get_stat(DROP).unwrap()), 2);
        drop(play);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn without_a_folder_nothing_is_kept() {
        let mut play = PlayStats::default();
        play.joined(true);
        play.award_from_server(OPEN_INVENTORY, 1);
        play.inventory_hint();
        play.tick();
        play.save_now();
        assert!(play.unlocked.is_empty() && play.hint.is_none());
    }
}
