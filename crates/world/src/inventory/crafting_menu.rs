//! `world.inventory.CraftingMenu`: the workbench's screen, with the 3 × 3 crafting grid.

use super::abstract_container_menu::{AbstractContainerMenu, MenuKind};
use super::container::Container;
use super::crafting_container::CraftingContainer;
use super::result_container::ResultContainer;
use super::slot::{Slot, SlotContainer, SlotKind};
use crate::entity::player::Player;
use crate::entity::player::player::player_drop;
use crate::ids::block as tile;
use crate::level::Level;

/// `CraftingMenu`'s fields: the grid, the result and the workbench it was opened at.
#[derive(Clone, Debug)]
pub struct CraftingMenu {
    pub craft_slots: CraftingContainer,
    pub result_slots: ResultContainer,
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl CraftingMenu {
    /// `new CraftingMenu(inventory, level, x, y, z)`: the result (slot 0), the grid (1-9), the inventory (10-36) and
    /// the hotbar (37-45).
    #[allow(clippy::new_ret_no_self)]
    pub fn new(x: i32, y: i32, z: i32) -> AbstractContainerMenu {
        let mut menu = AbstractContainerMenu::new(MenuKind::Crafting(CraftingMenu {
            craft_slots: CraftingContainer::new(3, 3),
            result_slots: ResultContainer::new(),
            x,
            y,
            z,
        }));
        menu.add_slot(Slot::of_kind(SlotKind::Result, SlotContainer::Result, 0, 124, 35));
        for i in 0..3 {
            for j in 0..3 {
                menu.add_slot(Slot::new(SlotContainer::Craft, j + i * 3, 30 + j * 18, 17 + i * 18));
            }
        }
        for i in 0..3 {
            for j in 0..9 {
                menu.add_slot(Slot::new(SlotContainer::Inventory, j + i * 9 + 9, 8 + j * 18, 84 + i * 18));
            }
        }
        for slot in 0..9 {
            menu.add_slot(Slot::new(SlotContainer::Inventory, slot, 8 + slot * 18, 142));
        }
        menu.slots_changed();
        menu
    }

    /// Where `shiftClicked` moves a slot's stack (see [`super::InventoryMenu`]'s).
    pub(crate) fn shift_range(slot_index: i32) -> (i32, i32, bool) {
        if slot_index == 0 {
            (10, 46, true)
        } else if (10..37).contains(&slot_index) {
            (37, 46, false)
        } else if (37..46).contains(&slot_index) {
            (10, 37, false)
        } else {
            (10, 46, false)
        }
    }

    /// `removed(player)`'s own part: where the level is not a client's, what is on the grid is thrown out. The grid is
    /// not emptied, as in Java; the menu is thrown away.
    pub(crate) fn removed(menu: &mut AbstractContainerMenu, p: &mut dyn Player, level: &mut Level) {
        if level.is_online {
            return;
        }
        for slot in 0..9 {
            let MenuKind::Crafting(m) = &menu.kind else { return };
            if let Some(item) = m.craft_slots.get_item(slot).cloned() {
                player_drop(p, level, Some(item), false);
            }
        }
    }

    /// `stillValid(player)`: the workbench is still there and the player within 8 blocks of its centre.
    pub fn still_valid(&self, p: &dyn Player, level: &Level) -> bool {
        if level.get_tile(self.x, self.y, self.z) != tile::WORK_BENCH {
            false
        } else {
            !(p.base().distance_to_sqr_xyz(self.x as f64 + 0.5, self.y as f64 + 0.5, self.z as f64 + 0.5) > 64.0)
        }
    }
}
