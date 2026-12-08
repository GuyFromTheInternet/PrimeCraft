//! `stats.Achievements`: the sixteen achievements, in the order the map lists them (Java:
//! `net.minecraft.stats.Achievements`).
//!
//! Each constant is the achievement's stat id. [`super::Stats`] makes them, last of all the stats, and keeps
//! `Achievements.achievements` and the map's bounds (`minX`, `minY`, `maxX`, `maxY`).

use crate::ids::{block as tile, item};

/// An achievement's stat id is this plus its number.
pub const BASE: i32 = 5242880;

pub const OPEN_INVENTORY: i32 = BASE;
pub const MINE_WOOD: i32 = BASE + 1;
pub const BUILD_WORK_BENCH: i32 = BASE + 2;
pub const BUILD_PICKAXE: i32 = BASE + 3;
pub const BUILD_FURNACE: i32 = BASE + 4;
pub const ACQUIRE_IRON: i32 = BASE + 5;
pub const BUILD_HOE: i32 = BASE + 6;
pub const MAKE_BREAD: i32 = BASE + 7;
pub const BAKE_CAKE: i32 = BASE + 8;
pub const BUILD_BETTER_PICKAXE: i32 = BASE + 9;
pub const COOK_FISH: i32 = BASE + 10;
pub const ON_A_RAIL: i32 = BASE + 11;
pub const BUILD_SWORD: i32 = BASE + 12;
pub const KILL_ENEMY: i32 = BASE + 13;
pub const KILL_COW: i32 = BASE + 14;
pub const FLY_PIG: i32 = BASE + 15;

/// One `new Achievement(id, name, x, y, icon, parent)` with its setters.
pub(crate) struct AchievementDef {
    pub id: i32,
    /// `"achievement." + name`.
    pub key: &'static str,
    /// `"achievement." + name + ".desc"`.
    pub description_key: &'static str,
    pub x: i32,
    pub y: i32,
    /// The icon's block or item id (`new ItemInstance(tile)` or `new ItemInstance(item)`: one, aux 0).
    pub icon: i32,
    pub parent: Option<i32>,
    pub local_only: bool,
    pub other_frame: bool,
}

const fn def(
    id: i32,
    key: &'static str,
    description_key: &'static str,
    x: i32,
    y: i32,
    icon: i32,
    parent: Option<i32>,
) -> AchievementDef {
    AchievementDef { id, key, description_key, x, y, icon, parent, local_only: false, other_frame: false }
}

/// `Achievements`' static fields, in order.
pub(crate) const ACHIEVEMENTS: [AchievementDef; 16] = [
    AchievementDef {
        local_only: true,
        ..def(OPEN_INVENTORY, "achievement.openInventory", "achievement.openInventory.desc", 0, 0, item::BOOK, None)
    },
    def(MINE_WOOD, "achievement.mineWood", "achievement.mineWood.desc", 2, 1, tile::TREE_TRUNK, Some(OPEN_INVENTORY)),
    def(
        BUILD_WORK_BENCH,
        "achievement.buildWorkBench",
        "achievement.buildWorkBench.desc",
        4,
        -1,
        tile::WORK_BENCH,
        Some(MINE_WOOD),
    ),
    def(
        BUILD_PICKAXE,
        "achievement.buildPickaxe",
        "achievement.buildPickaxe.desc",
        4,
        2,
        item::PICK_AXE_WOOD,
        Some(BUILD_WORK_BENCH),
    ),
    def(
        BUILD_FURNACE,
        "achievement.buildFurnace",
        "achievement.buildFurnace.desc",
        3,
        4,
        tile::FURNACE_LIT,
        Some(BUILD_PICKAXE),
    ),
    def(
        ACQUIRE_IRON,
        "achievement.acquireIron",
        "achievement.acquireIron.desc",
        1,
        4,
        item::IRON_INGOT,
        Some(BUILD_FURNACE),
    ),
    def(BUILD_HOE, "achievement.buildHoe", "achievement.buildHoe.desc", 2, -3, item::HOE_WOOD, Some(BUILD_WORK_BENCH)),
    def(MAKE_BREAD, "achievement.makeBread", "achievement.makeBread.desc", -1, -3, item::BREAD, Some(BUILD_HOE)),
    def(BAKE_CAKE, "achievement.bakeCake", "achievement.bakeCake.desc", 0, -5, item::CAKE, Some(BUILD_HOE)),
    def(
        BUILD_BETTER_PICKAXE,
        "achievement.buildBetterPickaxe",
        "achievement.buildBetterPickaxe.desc",
        6,
        2,
        item::PICK_AXE_STONE,
        Some(BUILD_PICKAXE),
    ),
    def(COOK_FISH, "achievement.cookFish", "achievement.cookFish.desc", 2, 6, item::FISH_COOKED, Some(BUILD_FURNACE)),
    AchievementDef {
        other_frame: true,
        ..def(ON_A_RAIL, "achievement.onARail", "achievement.onARail.desc", 2, 3, tile::RAIL, Some(ACQUIRE_IRON))
    },
    def(
        BUILD_SWORD,
        "achievement.buildSword",
        "achievement.buildSword.desc",
        6,
        -1,
        item::SWORD_WOOD,
        Some(BUILD_WORK_BENCH),
    ),
    def(KILL_ENEMY, "achievement.killEnemy", "achievement.killEnemy.desc", 8, -1, item::BONE, Some(BUILD_SWORD)),
    def(KILL_COW, "achievement.killCow", "achievement.killCow.desc", 7, -3, item::LEATHER, Some(BUILD_SWORD)),
    AchievementDef {
        other_frame: true,
        ..def(FLY_PIG, "achievement.flyPig", "achievement.flyPig.desc", 8, -4, item::SADDLE, Some(KILL_COW))
    },
];
