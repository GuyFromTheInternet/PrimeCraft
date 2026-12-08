//! The player's statistics on this machine: the counts, the unlocked achievements, and the stats files (Java:
//! `net.minecraft.stats.PlayerStats`, `StatsSyncher` and `SaltedMD5`, with the part of the `argo` JSON library they
//! read with).
//!
//! The stats themselves, and what world code awards, are `pc_world::stats`. Here:
//! - [`PlayerStats`] keeps the counts. The client's own player awards it what the client counts
//!   ([`PlayerStats::award_from_player`]); `IncreaseStat` packets bring the rest ([`PlayerStats::award_from_server`]).
//!   Both return the achievement the popup shows when one is unlocked.
//! - [`StatsSyncher`] reads and writes the files on a thread of its own, in b1.7.3's format, with its checksums.
//! - [`PlayStats`] is what play keeps: the stats, and the achievements for the popup.

pub mod json;
pub mod play_stats;
pub mod player_stats;
pub mod salted_md5;
pub mod stats_syncher;

pub use play_stats::PlayStats;
pub use player_stats::{PlayerStats, StatMap, StatsFileError};
pub use salted_md5::SaltedMd5;
pub use stats_syncher::StatsSyncher;
