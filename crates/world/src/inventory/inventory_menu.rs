//! `world.inventory.InventoryMenu`: the player's own screen, with the 2 × 2 crafting grid, the armour slots, the
//! inventory and the hotbar. Every player has one, open whenever no other menu is.

use super::abstract_container_menu::{AbstractContainerMenu, MenuKind};
use super::container::Container;
use super::crafting_container::CraftingContainer;
use super::result_container::ResultContainer;
use super::slot::{Slot, SlotContainer, SlotKind};
use crate::entity::player::Player;
use crate::entity::player::player::player_drop;
use crate::level::Level;

/// `InventoryMenu`'s fields.
#[derive(Clone, Debug)]
pub struct InventoryMenu {
    pub craft_slots: CraftingContainer,
    pub result_slots: ResultContainer,
    /// `active`: whether this is the side that acts (the server's, or the single-player client's). Nothing reads it in
    /// b1.7.3.
    pub active: bool,
}

impl InventoryMenu {
    /// `new InventoryMenu(inventory, active)`: the result (slot 0), the grid (1-4), the armour from the helmet down
    /// (5-8), the inventory (9-35) and the hotbar (36-44).
    #[allow(clippy::new_ret_no_self)]
    pub fn new(active: bool) -> AbstractContainerMenu {
        let mut menu = AbstractContainerMenu::new(MenuKind::Inventory(InventoryMenu {
            craft_slots: CraftingContainer::new(2, 2),
            result_slots: ResultContainer::new(),
            active,
        }));
        menu.add_slot(Slot::of_kind(SlotKind::Result, SlotContainer::Result, 0, 144, 36));
        for i in 0..2 {
            for j in 0..2 {
                menu.add_slot(Slot::new(SlotContainer::Craft, j + i * 2, 88 + j * 18, 26 + i * 18));
            }
        }
        for i in 0..4 {
            menu.add_slot(Slot::of_kind(SlotKind::Armor(i), SlotContainer::Inventory, 40 - 1 - i, 8, 8 + i * 18));
        }
        for i in 0..3 {
            for j in 0..9 {
                menu.add_slot(Slot::new(SlotContainer::Inventory, j + (i + 1) * 9, 8 + j * 18, 84 + i * 18));
            }
        }
        for slot in 0..9 {
            menu.add_slot(Slot::new(SlotContainer::Inventory, slot, 8 + slot * 18, 142));
        }
        menu.slots_changed();
        menu
    }

    /// Where `shiftClicked` moves a slot's stack: the result into the inventory and hotbar from the end, the inventory
    /// to the hotbar, the hotbar to the inventory, the grid and armour to either.
    pub(crate) fn shift_range(slot_index: i32) -> (i32, i32, bool) {
        if slot_index == 0 {
            (9, 45, true)
        } else if (9..36).contains(&slot_index) {
            (36, 45, false)
        } else if (36..45).contains(&slot_index) {
            (9, 36, false)
        } else {
            (9, 45, false)
        }
    }

    /// `removed(player)`'s own part: what is on the grid is thrown out and the grid emptied.
    pub(crate) fn removed(menu: &mut AbstractContainerMenu, p: &mut dyn Player, level: &mut Level) {
        for slot in 0..4 {
            let MenuKind::Inventory(m) = &mut menu.kind else { return };
            let Some(item) = m.craft_slots.get_item(slot).cloned() else { continue };
            player_drop(p, level, Some(item), false);
            if let MenuKind::Inventory(m) = &mut menu.kind {
                m.craft_slots.set_item(slot, None);
            }
            menu.craft_changed();
        }
    }
}
