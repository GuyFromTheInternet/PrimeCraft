//! `world.inventory.TrapMenu`: the dispenser's screen. A shift-click on it moves nothing.

use super::abstract_container_menu::{AbstractContainerMenu, MenuKind};
use super::container::ContainerRef;
use super::slot::{Slot, SlotContainer};

/// `TrapMenu`'s fields.
#[derive(Debug)]
pub struct TrapMenu {
    pub trap: ContainerRef,
}

impl TrapMenu {
    /// `new TrapMenu(inventory, trap)`: the dispenser's 3 × 3 slots, then the inventory and the hotbar.
    #[allow(clippy::new_ret_no_self)]
    pub fn new(trap: ContainerRef) -> AbstractContainerMenu {
        let mut menu = AbstractContainerMenu::new(MenuKind::Trap(TrapMenu { trap }));
        for i in 0..3 {
            for j in 0..3 {
                menu.add_slot(Slot::new(SlotContainer::Container, j + i * 3, 62 + j * 18, 17 + i * 18));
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
        menu
    }
}
