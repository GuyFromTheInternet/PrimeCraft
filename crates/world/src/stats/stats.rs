//! `stats.Stats`: every stat, by id and in the lists the screens show, and the per-block and per-item arrays (Java:
//! `net.minecraft.stats.Stats`, with `Achievements`' list and bounds).
//!
//! Java built the stats across three classes' static initialisers: `Minecraft` calls `Stats.init()` first, and making
//! the mined stats touches `Tile.tiles`, which starts `Tile`, which starts `Item`. Item's static block ends with
//! `initItemStats`, then Tile's with `initTileStats`, which makes the crafted stats once both are done; then the mined
//! stats, then the achievements. [`Stats::build`] makes them in that order, so `allStats` is Java's.

use super::achievement::{Achievement, DescriptionFormatter};
use super::achievement_ids;
use super::achievements::{ACHIEVEMENTS, OPEN_INVENTORY};
use super::stat::{Stat, StatKind, StatName};
use super::stat_value_format::StatValueFormat;
use crate::block::blocks;
use crate::ids::block as tile;
use crate::item::ItemStack;
use crate::item::crafting::FurnaceRecipes;
use crate::item::crafting::recipes::Recipes;
use crate::item::items;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

pub const START_GAME: i32 = 1000;
pub const CREATE_WORLD: i32 = 1001;
pub const LOAD_WORLD: i32 = 1002;
pub const JOIN_MULTIPLAYER: i32 = 1003;
pub const LEAVE_GAME: i32 = 1004;
pub const PLAY_ONE_MINUTE: i32 = 1100;
pub const WALK_ONE_CM: i32 = 2000;
pub const SWIM_ONE_CM: i32 = 2001;
pub const FALL_ONE_CM: i32 = 2002;
pub const CLIMB_ONE_CM: i32 = 2003;
pub const FLY_ONE_CM: i32 = 2004;
pub const DIVE_ONE_CM: i32 = 2005;
pub const MINECART_ONE_CM: i32 = 2006;
pub const BOAT_ONE_CM: i32 = 2007;
pub const PIG_ONE_CM: i32 = 2008;
pub const JUMP: i32 = 2010;
pub const DROP: i32 = 2011;
pub const DAMAGE_DEALT: i32 = 2020;
pub const DAMAGE_TAKEN: i32 = 2021;
pub const DEATHS: i32 = 2022;
pub const MOB_KILLS: i32 = 2023;
pub const PLAYER_KILLS: i32 = 2024;
pub const FISH_CAUGHT: i32 = 2025;

/// A block's mined stat is this plus its id (`blockMined`).
pub const BLOCK_MINED_BASE: i32 = 16777216;
/// `itemCrafted`'s ids.
pub const ITEM_CRAFTED_BASE: i32 = 16842752;
/// `itemUsed`'s ids.
pub const ITEM_USED_BASE: i32 = 16908288;
/// `itemBroken`'s ids.
pub const ITEM_BROKEN_BASE: i32 = 16973824;

/// `Tile.tiles.length`: item ids from here are items; below, blocks.
const TILES: i32 = 256;
/// `Item.items.length`, the length of the item arrays.
const ITEMS: i32 = 32000;

/// The general stats, in `Stats`' order: id, name key, format, local only.
const GENERAL: [(i32, &str, StatValueFormat, bool); 23] = {
    use StatValueFormat::{Distance, Plain, Time};
    [
        (START_GAME, "stat.startGame", Plain, true),
        (CREATE_WORLD, "stat.createWorld", Plain, true),
        (LOAD_WORLD, "stat.loadWorld", Plain, true),
        (JOIN_MULTIPLAYER, "stat.joinMultiplayer", Plain, true),
        (LEAVE_GAME, "stat.leaveGame", Plain, true),
        (PLAY_ONE_MINUTE, "stat.playOneMinute", Time, true),
        (WALK_ONE_CM, "stat.walkOneCm", Distance, true),
        (SWIM_ONE_CM, "stat.swimOneCm", Distance, true),
        (FALL_ONE_CM, "stat.fallOneCm", Distance, true),
        (CLIMB_ONE_CM, "stat.climbOneCm", Distance, true),
        (FLY_ONE_CM, "stat.flyOneCm", Distance, true),
        (DIVE_ONE_CM, "stat.diveOneCm", Distance, true),
        (MINECART_ONE_CM, "stat.minecartOneCm", Distance, true),
        (BOAT_ONE_CM, "stat.boatOneCm", Distance, true),
        (PIG_ONE_CM, "stat.pigOneCm", Distance, true),
        (JUMP, "stat.jump", Plain, true),
        (DROP, "stat.drop", Plain, true),
        (DAMAGE_DEALT, "stat.damageDealt", Plain, false),
        (DAMAGE_TAKEN, "stat.damageTaken", Plain, false),
        (DEATHS, "stat.deaths", Plain, false),
        (MOB_KILLS, "stat.mobKills", Plain, false),
        (PLAYER_KILLS, "stat.playerKills", Plain, false),
        (FISH_CAUGHT, "stat.fishCaught", Plain, false),
    ]
};

/// `mergeVariants`: the blocks that count as another. Each lit, flowing or doubled form counts as its plain one.
/// b1.7.3 merged still lava with itself, not with lava: kept.
const VARIANTS: [(i32, i32); 11] = [
    (tile::CALM_WATER, tile::WATER),
    (tile::CALM_LAVA, tile::CALM_LAVA),
    (tile::LIT_PUMPKIN, tile::PUMPKIN),
    (tile::FURNACE_LIT, tile::FURNACE),
    (tile::RED_STONE_ORE_LIT, tile::RED_STONE_ORE),
    (tile::DIODE_ON, tile::DIODE_OFF),
    (tile::NOT_GATE_ON, tile::NOT_GATE_OFF),
    (tile::MUSHROOM2, tile::MUSHROOM1),
    (tile::STONE_SLAB, tile::STONE_SLAB_HALF),
    (tile::GRASS, tile::DIRT),
    (tile::FARMLAND, tile::DIRT),
];

/// An empty slot of an array.
const NONE: u16 = u16::MAX;

/// The four arrays of `Stats`.
#[derive(Clone, Copy)]
enum Array {
    Mined,
    Crafted,
    Used,
    Broken,
}

/// See the module docs. Lists and arrays hold indices into `stats`, every stat ever registered.
pub struct Stats {
    stats: Vec<Stat>,
    /// `idToStatMap`. A stat `mergeVariants` took out of the lists is still here, as in Java.
    by_id: HashMap<i32, u16>,
    /// `allStats`.
    all: Vec<u16>,
    general: Vec<u16>,
    /// `itemStats`: the used stats of items (not blocks), which the statistics screen's item list starts from.
    item_stats: Vec<u16>,
    /// `blockStats`: the mined stats.
    block_stats: Vec<u16>,
    /// `Achievements.achievements`.
    achievements: Vec<u16>,
    block_mined: Vec<u16>,
    item_crafted: Vec<u16>,
    item_used: Vec<u16>,
    item_broken: Vec<u16>,
    /// `Achievements.minX`, `minY`, `maxX` and `maxY`: the map's extent, in its 24-pixel cells. They start at 0.
    pub min_x: i32,
    pub min_y: i32,
    pub max_x: i32,
    pub max_y: i32,
}

static STATS: LazyLock<Stats> = LazyLock::new(Stats::build);

/// Every stat, made on first use (Java: `Stats.init()`).
pub fn stats() -> &'static Stats {
    &STATS
}

impl Stats {
    /// `getStat(id)`: the stat with this id.
    pub fn get_stat(&self, id: i32) -> Option<&Stat> {
        self.by_id.get(&id).map(|&i| &self.stats[i as usize])
    }

    fn list<'a>(&'a self, list: &'a [u16]) -> impl ExactSizeIterator<Item = &'a Stat> + 'a {
        list.iter().map(|&i| &self.stats[i as usize])
    }

    /// Every stat registered, in order: `allStats` with the ones `mergeVariants` took out of it, which the id map
    /// still finds.
    pub fn registered(&self) -> impl ExactSizeIterator<Item = &Stat> + '_ {
        self.stats.iter()
    }

    /// `allStats`, in order.
    pub fn all_stats(&self) -> impl ExactSizeIterator<Item = &Stat> + '_ {
        self.list(&self.all)
    }

    /// `general`: the general list of the statistics screen.
    pub fn general(&self) -> impl ExactSizeIterator<Item = &Stat> + '_ {
        self.list(&self.general)
    }

    /// `itemStats`: the used stat of each item (not of the blocks), by id.
    pub fn item_stats(&self) -> impl ExactSizeIterator<Item = &Stat> + '_ {
        self.list(&self.item_stats)
    }

    /// `blockStats`: the mined stat of each block that has one, by id.
    pub fn block_stats(&self) -> impl ExactSizeIterator<Item = &Stat> + '_ {
        self.list(&self.block_stats)
    }

    /// `Achievements.achievements`, in the map's order.
    pub fn achievements(&self) -> impl ExactSizeIterator<Item = &Stat> + '_ {
        self.list(&self.achievements)
    }

    fn slot(&self, array: &[u16], id: i32) -> Option<&Stat> {
        let i = *array.get(usize::try_from(id).ok()?)?;
        (i != NONE).then(|| &self.stats[i as usize])
    }

    /// `blockMined[id]`: the block's mined stat, if it has one. A variant gives its plain block's.
    pub fn block_mined(&self, id: i32) -> Option<&Stat> {
        self.slot(&self.block_mined, id)
    }

    /// `itemCrafted[id]`: the stat of an item a recipe or the furnace makes.
    pub fn item_crafted(&self, id: i32) -> Option<&Stat> {
        self.slot(&self.item_crafted, id)
    }

    /// `itemUsed[id]`: every item has one.
    pub fn item_used(&self, id: i32) -> Option<&Stat> {
        self.slot(&self.item_used, id)
    }

    /// `itemBroken[id]`: the stat of an item that wears out.
    pub fn item_broken(&self, id: i32) -> Option<&Stat> {
        self.slot(&self.item_broken, id)
    }

    /// An achievement's `parent`.
    pub fn get_parent(&self, achievement: &Stat) -> Option<&Stat> {
        achievement.as_achievement()?.parent.and_then(|id| self.get_stat(id))
    }

    fn build() -> Stats {
        let mut s = Stats {
            stats: Vec::new(),
            by_id: HashMap::new(),
            all: Vec::new(),
            general: Vec::new(),
            item_stats: Vec::new(),
            block_stats: Vec::new(),
            achievements: Vec::new(),
            block_mined: vec![NONE; TILES as usize],
            item_crafted: vec![NONE; ITEMS as usize],
            item_used: vec![NONE; ITEMS as usize],
            item_broken: vec![NONE; ITEMS as usize],
            min_x: 0,
            min_y: 0,
            max_x: 0,
            max_y: 0,
        };
        for (id, key, format, local_only) in GENERAL {
            let mut stat = Stat::new(id, StatName::Key(key), format, StatKind::General);
            stat.local_only = local_only;
            let i = s.register(stat);
            s.general.push(i);
        }
        // initItemStats, at the end of Item's static block.
        s.create_used_stats(TILES, ITEMS);
        s.create_broken_stats(TILES, ITEMS);
        // initTileStats, at the end of Tile's static block: both are done, so the crafted stats too.
        s.create_used_stats(0, TILES);
        s.create_broken_stats(0, TILES);
        s.init_crafted_stats();
        s.create_mined_stats();
        s.create_achievements();
        s
    }

    /// `Stat.register()`: into `allStats` and the id map, with its map id.
    fn register(&mut self, mut stat: Stat) -> u16 {
        if let Some(&old) = self.by_id.get(&stat.id) {
            panic!("Duplicate stat id: {:?} and {:?} at id {}", self.stats[old as usize].name, stat.name, stat.id);
        }
        stat.map_id = achievement_ids::get(stat.id);
        let i = u16::try_from(self.stats.len()).ok().filter(|&i| i != NONE).expect("fewer stats than 65535");
        self.by_id.insert(stat.id, i);
        self.all.push(i);
        self.stats.push(stat);
        i
    }

    /// `new ItemStat(base + id, name, id).register()`.
    fn item_stat(&mut self, base: i32, name: StatName, id: i32) -> u16 {
        self.register(Stat::new(base + id, name, StatValueFormat::Plain, StatKind::Item { item_id: id }))
    }

    fn array_mut(&mut self, array: Array) -> &mut Vec<u16> {
        match array {
            Array::Mined => &mut self.block_mined,
            Array::Crafted => &mut self.item_crafted,
            Array::Used => &mut self.item_used,
            Array::Broken => &mut self.item_broken,
        }
    }

    /// `createUsedStats(stats, "stat.useItem", 16908288, from, to)`: every item; the items past the blocks go in
    /// `itemStats` too.
    fn create_used_stats(&mut self, from: i32, to: i32) {
        for i in from..to {
            if items().get(i).is_some() {
                let stat = self.item_stat(ITEM_USED_BASE, StatName::Item("stat.useItem", i), i);
                self.item_used[i as usize] = stat;
                if i >= TILES {
                    self.item_stats.push(stat);
                }
            }
        }
        self.merge_variants(Array::Used);
    }

    /// `createBrokenStats(stats, "stat.breakItem", 16973824, from, to)`: the items that wear out.
    fn create_broken_stats(&mut self, from: i32, to: i32) {
        for i in from..to {
            if items().get(i).is_some_and(|item| item.can_be_depleted()) {
                let stat = self.item_stat(ITEM_BROKEN_BASE, StatName::Item("stat.breakItem", i), i);
                self.item_broken[i as usize] = stat;
            }
        }
        self.merge_variants(Array::Broken);
    }

    /// `initCraftedStats()`: a crafted stat for each item a recipe or the furnace makes, in the order Java's
    /// `HashSet<Integer>` of their ids gave.
    fn init_crafted_stats(&mut self) {
        let mut ids: Vec<i32> = Recipes::get_instance().get_recipes().iter().map(|r| r.get_result().id).collect();
        // FurnaceRecipes' HashMap, iterated by bucket. Within a bucket Java went by insertion; here by id. That
        // never changes the order of the set: every result whose input shares a bucket is either made by a recipe
        // already or lands in a bucket of its own (the registry test holds `allStats` to Java's).
        let mut furnace: Vec<(i32, i32)> =
            FurnaceRecipes::get_instance().get_recipes().iter().map(|(&input, result)| (input, result.id)).collect();
        furnace.sort_by_key(|&(input, _)| (java_bucket(input, 16), input));
        ids.extend(furnace.into_iter().map(|(_, result)| result));
        for id in java_hash_set_order(ids) {
            if items().get(id).is_some() {
                let stat = self.item_stat(ITEM_CRAFTED_BASE, StatName::Item("stat.craftItem", id), id);
                self.item_crafted[id as usize] = stat;
            }
        }
        self.merge_variants(Array::Crafted);
    }

    /// `createMinedStats("stat.mineBlock", 16777216)`: the blocks with a mined stat.
    fn create_mined_stats(&mut self) {
        for i in 0..TILES {
            if blocks().get(i).is_some_and(|b| b.has_mined_stat()) {
                let stat = self.item_stat(BLOCK_MINED_BASE, StatName::Block("stat.mineBlock", i), i);
                self.block_mined[i as usize] = stat;
                self.block_stats.push(stat);
            }
        }
        self.merge_variants(Array::Mined);
    }

    /// `Achievements`' static fields: each `new Achievement(...)`, which widens the map's bounds, then `register()`.
    fn create_achievements(&mut self) {
        for def in &ACHIEVEMENTS {
            self.min_x = self.min_x.min(def.x);
            self.min_y = self.min_y.min(def.y);
            self.max_x = self.max_x.max(def.x);
            self.max_y = self.max_y.max(def.y);
            let achievement = Achievement {
                x: def.x,
                y: def.y,
                parent: def.parent,
                description_key: def.description_key,
                // Minecraft's constructor gives "Taking Inventory" its formatter.
                description_formatter: (def.id == OPEN_INVENTORY).then_some(DescriptionFormatter::InventoryKey),
                icon: ItemStack::new(def.icon, 1, 0),
                other_frame: def.other_frame,
            };
            let mut stat = Stat::new(
                def.id,
                StatName::Key(def.key),
                StatValueFormat::Plain,
                StatKind::Achievement(Box::new(achievement)),
            );
            stat.local_only = def.local_only;
            let i = self.register(stat);
            self.achievements.push(i);
        }
    }

    /// `mergeVariants(stats)`.
    fn merge_variants(&mut self, array: Array) {
        let mut stats = std::mem::take(self.array_mut(array));
        for (from, to) in VARIANTS {
            self.merge_stat(&mut stats, from as usize, to as usize);
        }
        *self.array_mut(array) = stats;
    }

    /// `mergeStat(stats, from, to)`: the variant's stat stands for the plain block where that has none. Otherwise the
    /// variant's own stat leaves the lists (it stays in the id map) and its slot takes the plain block's.
    fn merge_stat(&mut self, stats: &mut [u16], from: usize, to: usize) {
        if stats[from] != NONE && stats[to] == NONE {
            stats[to] = stats[from];
        } else {
            let gone = stats[from];
            // List.remove(null) finds nothing to remove.
            if gone != NONE {
                for list in [&mut self.all, &mut self.block_stats, &mut self.general] {
                    if let Some(at) = list.iter().position(|&i| i == gone) {
                        list.remove(at);
                    }
                }
            }
            stats[from] = stats[to];
        }
    }
}

/// `HashMap.hash(key)` for an `Integer` key, masked to a table of `n` buckets.
fn java_bucket(key: i32, n: usize) -> usize {
    let h = key ^ ((key as u32) >> 16) as i32;
    h as usize & (n - 1)
}

/// The order a `java.util.HashSet<Integer>` iterates the values added to it, in the order given: by bucket, then by
/// first addition. The table starts at 16 buckets and doubles each time it passes three quarters full. A bucket of 8
/// or more would become a tree, which this does not model; none comes near it.
pub(crate) fn java_hash_set_order(values: impl IntoIterator<Item = i32>) -> Vec<i32> {
    let mut seen = HashSet::new();
    let mut order = Vec::new();
    let (mut n, mut threshold) = (16usize, 12usize);
    for v in values {
        if seen.insert(v) {
            order.push(v);
            if order.len() > threshold {
                n *= 2;
                threshold *= 2;
            }
        }
    }
    order.sort_by_key(|&v| java_bucket(v, n));
    order
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_set_order_is_by_bucket_then_first_added() {
        // 16 different values: 32 buckets.
        let order = java_hash_set_order([40, 8, 1, 33, 8, 2, 3, 4, 5, 6, 7, 9, 10, 11, 12, 13, 14]);
        assert_eq!(order, vec![1, 33, 2, 3, 4, 5, 6, 7, 40, 8, 9, 10, 11, 12, 13, 14]);
    }

    #[test]
    fn merged_variants_share_a_stat() {
        let s = stats();
        assert_eq!(s.block_mined(tile::GRASS).map(|st| st.id), Some(BLOCK_MINED_BASE + tile::DIRT));
        assert_eq!(s.item_used(tile::CALM_WATER).map(|st| st.id), Some(ITEM_USED_BASE + tile::WATER));
        // Still lava merged with itself: its stat stays in the array, out of the lists.
        let lava = s.item_used(tile::CALM_LAVA).unwrap();
        assert_eq!(lava.id, ITEM_USED_BASE + tile::CALM_LAVA);
        assert!(!s.all_stats().any(|st| st.id == lava.id));
        assert!(s.get_stat(lava.id).is_some());
    }
}
