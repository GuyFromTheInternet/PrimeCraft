//! `world.inventory.ResultSlot`: the crafting result. Nothing can be put there; taking from it crafts, using up one
//! of each stack on the grid. The slot itself is a [`super::SlotKind::Result`].

use super::abstract_container_menu::{AbstractContainerMenu, Taken};
use crate::entity::player::{Player, PlayerStat};
use crate::ids::{block as tile, item};
use crate::level::Level;

/// `onTake(carried)`: the stack is crafted (a map gets its number), the first of a few things earns an achievement,
/// and the grid gives up one of each stack (a milk bucket leaves its bucket).
pub(crate) fn on_take(menu: &mut AbstractContainerMenu, taken: Taken<'_>, p: &mut dyn Player, level: &mut Level) {
    if let Some(id) = menu.crafted(taken, p, level) {
        let achievement = match id {
            tile::WORK_BENCH => Some(PlayerStat::BuildWorkBench),
            item::PICK_AXE_WOOD => Some(PlayerStat::BuildPickaxe),
            tile::FURNACE => Some(PlayerStat::BuildFurnace),
            item::HOE_WOOD => Some(PlayerStat::BuildHoe),
            item::BREAD => Some(PlayerStat::MakeBread),
            item::CAKE => Some(PlayerStat::BakeCake),
            item::PICK_AXE_STONE => Some(PlayerStat::BuildBetterPickaxe),
            item::SWORD_WOOD => Some(PlayerStat::BuildSword),
            _ => None,
        };
        if let Some(achievement) = achievement {
            p.award_stat(achievement, 1);
        }
    }
    menu.use_up_craft_slots();
}
