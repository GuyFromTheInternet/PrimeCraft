//! What world code awards a player, and the server's half of counting it. Not a Java class: Java's world code held
//! `Stat` references (`Stats.jump`, `Achievements.mineWood`, `Stats.blockMined[id]`) and called
//! `player.awardStat(stat, count)`; here it names the stat with a [`PlayerStat`], and
//! [`Player::award_stat`](crate::entity::player::Player::award_stat) takes that.
//!
//! The players decide what an award does, as Java's subclasses did. `Player` itself counts nothing. The server's player
//! sends its client the stats [`Stat::counted_by_server`] picks ([`increase_stat_for`]); the client's own player
//! counts the rest (`pc_client::stats::PlayerStats::award_from_player`).

use super::achievements as a;
use super::stat::Stat;
use super::stats::{self as s, stats};
use crate::entity::Entity;

/// A stat world code awards a player (Java: a field of `Stats` or `Achievements`, or a slot of one of `Stats`'
/// arrays).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PlayerStat {
    PlayOneMinute,
    Deaths,
    PlayerKills,
    MobKills,
    Drop,
    DamageTaken,
    DamageDealt,
    Jump,
    DiveOneCm,
    SwimOneCm,
    ClimbOneCm,
    WalkOneCm,
    FlyOneCm,
    MinecartOneCm,
    BoatOneCm,
    PigOneCm,
    FallOneCm,
    FishCaught,
    /// `Achievements.openInventory`: the inventory screen opened.
    OpenInventory,
    /// `Achievements.onARail`.
    OnARail,
    /// `Achievements.killEnemy`.
    KillEnemy,
    /// `Achievements.flyPig`.
    FlyPig,
    /// `Achievements.mineWood`.
    MineWood,
    /// `Achievements.killCow`.
    KillCow,
    /// `Achievements.buildWorkBench`.
    BuildWorkBench,
    /// `Achievements.buildPickaxe`.
    BuildPickaxe,
    /// `Achievements.buildFurnace`.
    BuildFurnace,
    /// `Achievements.buildHoe`.
    BuildHoe,
    /// `Achievements.makeBread`.
    MakeBread,
    /// `Achievements.bakeCake`.
    BakeCake,
    /// `Achievements.buildBetterPickaxe`.
    BuildBetterPickaxe,
    /// `Achievements.buildSword`.
    BuildSword,
    /// `Achievements.acquireIron`.
    AcquireIron,
    /// `Achievements.cookFish`.
    CookFish,
    /// `Stats.blockMined[id]`, by block id.
    BlockMined(i32),
    /// `Stats.itemCrafted[id]`, by item id.
    ItemCrafted(i32),
    /// `Stats.itemUsed[id]`, by item id.
    ItemUsed(i32),
    /// `Stats.itemBroken[id]`, by item id.
    ItemBroken(i32),
}

impl PlayerStat {
    /// The stat it names. `None` where Java's was null: a block without a mined stat, an item no recipe makes, one
    /// that does not wear out. Every player's `awardStat` passed over a null stat.
    pub fn stat(self) -> Option<&'static Stat> {
        let all = stats();
        let id = match self {
            PlayerStat::BlockMined(id) => return all.block_mined(id),
            PlayerStat::ItemCrafted(id) => return all.item_crafted(id),
            PlayerStat::ItemUsed(id) => return all.item_used(id),
            PlayerStat::ItemBroken(id) => return all.item_broken(id),
            PlayerStat::PlayOneMinute => s::PLAY_ONE_MINUTE,
            PlayerStat::Deaths => s::DEATHS,
            PlayerStat::PlayerKills => s::PLAYER_KILLS,
            PlayerStat::MobKills => s::MOB_KILLS,
            PlayerStat::Drop => s::DROP,
            PlayerStat::DamageTaken => s::DAMAGE_TAKEN,
            PlayerStat::DamageDealt => s::DAMAGE_DEALT,
            PlayerStat::Jump => s::JUMP,
            PlayerStat::DiveOneCm => s::DIVE_ONE_CM,
            PlayerStat::SwimOneCm => s::SWIM_ONE_CM,
            PlayerStat::ClimbOneCm => s::CLIMB_ONE_CM,
            PlayerStat::WalkOneCm => s::WALK_ONE_CM,
            PlayerStat::FlyOneCm => s::FLY_ONE_CM,
            PlayerStat::MinecartOneCm => s::MINECART_ONE_CM,
            PlayerStat::BoatOneCm => s::BOAT_ONE_CM,
            PlayerStat::PigOneCm => s::PIG_ONE_CM,
            PlayerStat::FallOneCm => s::FALL_ONE_CM,
            PlayerStat::FishCaught => s::FISH_CAUGHT,
            PlayerStat::OpenInventory => a::OPEN_INVENTORY,
            PlayerStat::OnARail => a::ON_A_RAIL,
            PlayerStat::KillEnemy => a::KILL_ENEMY,
            PlayerStat::FlyPig => a::FLY_PIG,
            PlayerStat::MineWood => a::MINE_WOOD,
            PlayerStat::KillCow => a::KILL_COW,
            PlayerStat::BuildWorkBench => a::BUILD_WORK_BENCH,
            PlayerStat::BuildPickaxe => a::BUILD_PICKAXE,
            PlayerStat::BuildFurnace => a::BUILD_FURNACE,
            PlayerStat::BuildHoe => a::BUILD_HOE,
            PlayerStat::MakeBread => a::MAKE_BREAD,
            PlayerStat::BakeCake => a::BAKE_CAKE,
            PlayerStat::BuildBetterPickaxe => a::BUILD_BETTER_PICKAXE,
            PlayerStat::BuildSword => a::BUILD_SWORD,
            PlayerStat::AcquireIron => a::ACQUIRE_IRON,
            PlayerStat::CookFish => a::COOK_FISH,
        };
        all.get_stat(id)
    }
}

/// `player.awardStat(stat, count)` where Java's parameter was a `Player` and the Rust one is any entity: the item
/// and block methods take the player as an entity. Nothing happens for an entity that is not a player.
pub fn award(player: &mut dyn Entity, stat: PlayerStat, count: i32) {
    if let Some(p) = player.as_player_mut() {
        p.award_stat(stat, count);
    }
}

/// `ServerPlayer.awardStat(stat, count)`: the `IncreaseStat` its client gets, as `(stat id, amount)`, if the server
/// counts this stat ([`Stat::counted_by_server`]). b1.7.3 sent the amount in packets of at most 100, since it went in
/// a byte; `IncreaseStat` carries an int, so one packet carries it all, and the client adds up the same total.
pub fn increase_stat_for(stat: PlayerStat, count: i32) -> Option<(i32, i32)> {
    let stat = stat.stat()?;
    stat.counted_by_server().then_some((stat.id, count))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_named_stat_exists() {
        use PlayerStat::*;
        let named = [
            PlayOneMinute,
            Deaths,
            PlayerKills,
            MobKills,
            Drop,
            DamageTaken,
            DamageDealt,
            Jump,
            DiveOneCm,
            SwimOneCm,
            ClimbOneCm,
            WalkOneCm,
            FlyOneCm,
            MinecartOneCm,
            BoatOneCm,
            PigOneCm,
            FallOneCm,
            FishCaught,
            OpenInventory,
            OnARail,
            KillEnemy,
            FlyPig,
            MineWood,
            KillCow,
            BuildWorkBench,
            BuildPickaxe,
            BuildFurnace,
            BuildHoe,
            MakeBread,
            BakeCake,
            BuildBetterPickaxe,
            BuildSword,
            AcquireIron,
            CookFish,
        ];
        for stat in named {
            assert!(stat.stat().is_some(), "{stat:?}");
        }
        assert!(BlockMined(crate::ids::block::BED).stat().is_none(), "beds have no mined stat");
        assert!(ItemUsed(40000).stat().is_none());
    }

    #[test]
    fn the_server_sends_what_it_counts() {
        assert_eq!(increase_stat_for(PlayerStat::DamageTaken, 250), Some((s::DAMAGE_TAKEN, 250)));
        assert_eq!(increase_stat_for(PlayerStat::MineWood, 1), Some((a::MINE_WOOD, 1)));
        assert_eq!(increase_stat_for(PlayerStat::Drop, 1), Some((s::DROP, 1)));
        assert_eq!(increase_stat_for(PlayerStat::Jump, 1), None);
        assert_eq!(increase_stat_for(PlayerStat::OpenInventory, 1), None);
        assert_eq!(increase_stat_for(PlayerStat::BlockMined(crate::ids::block::BED), 1), None);
    }
}
