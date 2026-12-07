//! `world.inventory.FurnaceMenu`: the furnace's screen, and the furnace's progress sent to the client.

use super::abstract_container_menu::{AbstractContainerMenu, MenuKind};
use super::container::ContainerRef;
use super::slot::{Slot, SlotContainer, SlotKind};

/// `FurnaceMenu`'s fields: the furnace, and its progress as last sent (`tickCount`, `litTime`, `litDuration`).
#[derive(Debug)]
pub struct FurnaceMenu {
    pub furnace: ContainerRef,
    pub tc: i32,
    pub lt: i32,
    pub ld: i32,
}

impl FurnaceMenu {
    /// `new FurnaceMenu(inventory, furnace)`: what is smelted (slot 0), the fuel (1), the result (2), then the
    /// inventory (3-29) and the hotbar (30-38).
    #[allow(clippy::new_ret_no_self)]
    pub fn new(furnace: ContainerRef) -> AbstractContainerMenu {
        let mut menu = AbstractContainerMenu::new(MenuKind::Furnace(FurnaceMenu { furnace, tc: 0, lt: 0, ld: 0 }));
        menu.add_slot(Slot::new(SlotContainer::Container, 0, 56, 17));
        menu.add_slot(Slot::new(SlotContainer::Container, 1, 56, 53));
        menu.add_slot(Slot::of_kind(SlotKind::FurnaceResult, SlotContainer::Container, 2, 116, 35));
        for i in 0..3 {
            for j in 0..9 {
                menu.add_slot(Slot::new(SlotContainer::Inventory, j + i * 9 + 9, 8 + j * 18, 84 + i * 18));
            }
        }
        for slot in 0..9 {
            menu.add_slot(Slot::new(SlotContainer::Inventory, slot, 8 + slot * 18, 142));
        }
        menu
    }

    /// Where `shiftClicked` moves a slot's stack: the result into the inventory and hotbar from the end, the inventory
    /// to the hotbar, the hotbar to the inventory, the input and the fuel to either.
    pub(crate) fn shift_range(slot_index: i32) -> (i32, i32, bool) {
        if slot_index == 2 {
            (3, 39, true)
        } else if (3..30).contains(&slot_index) {
            (30, 39, false)
        } else if (30..39).contains(&slot_index) {
            (3, 30, false)
        } else {
            (3, 39, false)
        }
    }
}
