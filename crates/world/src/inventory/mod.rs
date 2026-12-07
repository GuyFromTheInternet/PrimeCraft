//! Containers and menus (Java: `world.Container` and its kin in `net.minecraft.world`, and
//! `net.minecraft.world.inventory`): numbered item slots, and the screens that show them and say what a click does.

pub mod abstract_container_menu;
pub mod compound_container;
pub mod container;
pub mod container_listener;
pub mod container_menu;
pub mod crafting_container;
pub mod crafting_menu;
pub mod furnace_menu;
pub mod furnace_result_slot;
pub mod inventory_menu;
pub mod result_container;
pub mod result_slot;
pub mod simple_container;
pub mod slot;
pub mod trap_menu;

pub use abstract_container_menu::{AbstractContainerMenu, MenuKind};
pub use compound_container::CompoundContainer;
pub use container::{Container, ContainerRef};
pub use container_listener::{ContainerListener, SimpleContainerListener};
pub use container_menu::ContainerMenu;
pub use crafting_container::CraftingContainer;
pub use crafting_menu::CraftingMenu;
pub use furnace_menu::FurnaceMenu;
pub use inventory_menu::InventoryMenu;
pub use result_container::ResultContainer;
pub use simple_container::SimpleContainer;
pub use slot::{Slot, SlotContainer, SlotKind};
pub use trap_menu::TrapMenu;
