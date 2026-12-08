//! Statistics and achievements (Java: `net.minecraft.stats`, the part both sides share).
//!
//! - [`stats()`] is `Stats`: every stat and achievement, made in b1.7.3's order with its id, name, value format and
//!   flags, and the arrays of the stats kept per block and per item (`blockMined`, `itemCrafted`, `itemUsed`,
//!   `itemBroken`).
//! - [`Stat`] is one of them; an achievement is a stat with an [`Achievement`] in it.
//! - [`PlayerStat`] is what world code awards a player: a general stat, an achievement, or a block's or an item's stat.
//!   [`Player::award_stat`](crate::entity::player::Player::award_stat) takes it.
//! - [`increase_stat_for`] is the server's half of counting: the `IncreaseStat` packet its player sends. The client
//!   keeps the counts and the unlocked achievements, and saves them (`pc_client::stats`).
//!
//! Names and descriptions are language keys. They read in the current language through a [`Translator`], which the
//! game's language implements.

pub mod achievement;
pub mod achievement_ids;
pub mod achievements;
pub mod player_stat;
pub mod stat;
pub mod stat_value_format;
pub mod stats;

pub use achievement::{Achievement, DescriptionFormatter};
pub use player_stat::{PlayerStat, award, increase_stat_for};
pub use stat::{Stat, StatKind, StatName, Translator};
pub use stat_value_format::StatValueFormat;
pub use stats::{Stats, stats};
