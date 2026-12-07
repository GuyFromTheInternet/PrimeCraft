//! `world.inventory.FurnaceResultSlot`: the furnace's output. Nothing can be put there; taking from it counts as
//! crafting. The slot itself is a [`super::SlotKind::FurnaceResult`].

use super::abstract_container_menu::{AbstractContainerMenu, Taken};
use crate::entity::player::{Player, PlayerStat};
use crate::ids::item;
use crate::level::Level;

/// `onTake(carried)`: the stack is crafted, an iron ingot or a cooked fish earns an achievement, then the plain slot's
/// `setChanged`.
pub(crate) fn on_take(
    menu: &mut AbstractContainerMenu,
    index: i32,
    taken: Taken<'_>,
    p: &mut dyn Player,
    level: &mut Level,
) {
    if let Some(id) = menu.crafted(taken, p, level) {
        if id == item::IRON_INGOT {
            p.award_stat(PlayerStat::AcquireIron, 1);
        }
        if id == item::FISH_COOKED {
            p.award_stat(PlayerStat::CookFish, 1);
        }
    }
    menu.slot_set_changed(index, p, level);
}
