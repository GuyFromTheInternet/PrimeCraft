//! Who hears of changes to a menu (`world.inventory.ContainerListener`) and to a simple container
//! (`world.ContainerListener`).
//!
//! The server's player listens to its open menu and sends what changed to its client (WP11, WP12). The two Java
//! interfaces had the same name; the simple container's is [`SimpleContainerListener`] here.

use super::abstract_container_menu::AbstractContainerMenu;
use super::simple_container::SimpleContainer;
use crate::item::ItemStack;

/// `world.inventory.ContainerListener`: hears a menu's slots and data change. `refreshContainer` is the server
/// tree's, called when the listener is added.
pub trait ContainerListener: Send + Sync {
    /// `refreshContainer(menu, items)`: every slot's stack, when the listener starts listening.
    fn refresh_container(&mut self, menu: &AbstractContainerMenu, items: &[Option<ItemStack>]);

    /// `slotChanged(menu, slotIndex, item)`.
    fn slot_changed(&mut self, menu: &AbstractContainerMenu, slot_index: i32, item: Option<&ItemStack>);

    /// `setContainerData(menu, id, value)`: the furnace's progress.
    fn set_container_data(&mut self, menu: &AbstractContainerMenu, id: i32, value: i32);
}

/// `world.ContainerListener`: hears a simple container change.
pub trait SimpleContainerListener: Send + Sync {
    /// `containerChanged(simpleContainer)`.
    fn container_changed(&mut self, container: &SimpleContainer);
}
