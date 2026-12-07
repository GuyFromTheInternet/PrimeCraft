//! `world.inventory.ContainerMenu`: a chest's screen (one chest, a double chest or a chest minecart), its rows above
//! the inventory.

use super::abstract_container_menu::{AbstractContainerMenu, MenuKind};
use super::container::ContainerRef;
use super::slot::{Slot, SlotContainer};
use crate::level::Level;

/// `ContainerMenu`'s fields.
#[derive(Debug)]
pub struct ContainerMenu {
    pub container: ContainerRef,
    /// `containerRows`: the container's size in rows of 9.
    pub container_rows: i32,
}

impl ContainerMenu {
    /// `new ContainerMenu(inventory, container)`: the container's rows, then the inventory and the hotbar, moved down
    /// by a row for each row past four.
    #[allow(clippy::new_ret_no_self)]
    pub fn new(container: ContainerRef, level: &Level) -> AbstractContainerMenu {
        let size = container.get_container_size(level);
        Self::with_size(container, size)
    }

    /// As [`ContainerMenu::new`], for a container of `size` slots that the level cannot show while the menu is made:
    /// a chest minecart opens its menu from its own `interact`, while it is out of the level (`Player.openContainer`
    /// passes its size).
    pub fn with_size(container: ContainerRef, size: i32) -> AbstractContainerMenu {
        let container_rows = size / 9;
        let mut menu = AbstractContainerMenu::new(MenuKind::Container(ContainerMenu { container, container_rows }));
        let yo = (container_rows - 4) * 18;
        for i in 0..container_rows {
            for j in 0..9 {
                menu.add_slot(Slot::new(SlotContainer::Container, j + i * 9, 8 + j * 18, 18 + i * 18));
            }
        }
        for i in 0..3 {
            for j in 0..9 {
                menu.add_slot(Slot::new(SlotContainer::Inventory, j + i * 9 + 9, 8 + j * 18, 103 + i * 18 + yo));
            }
        }
        for slot in 0..9 {
            menu.add_slot(Slot::new(SlotContainer::Inventory, slot, 8 + slot * 18, 161 + yo));
        }
        menu
    }

    /// Where `shiftClicked` moves a slot's stack: the container's into the inventory and hotbar from the end, the
    /// player's into the container.
    pub(crate) fn shift_range(&self, slot_index: i32, slots: i32) -> (i32, i32, bool) {
        if slot_index < self.container_rows * 9 {
            (self.container_rows * 9, slots, true)
        } else {
            (0, self.container_rows * 9, false)
        }
    }
}
