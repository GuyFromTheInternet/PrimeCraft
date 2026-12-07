//! `world.inventory.Slot`: one place in a menu, showing one slot of a container at a place on the screen.
//!
//! A slot names its container ([`SlotContainer`]) rather than holding it; the menu reads and writes through it (see
//! `AbstractContainerMenu`). The slot classes are [`SlotKind`]s: the plain slot, the crafting result
//! (`ResultSlot`), the furnace's output (`FurnaceResultSlot`) and the inventory menu's armour slots (an anonymous
//! class in Java).

use crate::block::Icon;
use crate::ids::block as tile;
use crate::item::ItemStack;
use crate::item::armor::ArmorItem;

/// Which of its menu's containers a slot shows.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SlotContainer {
    /// The player's inventory.
    Inventory,
    /// The menu's crafting grid.
    Craft,
    /// The menu's crafting result.
    Result,
    /// The menu's other container: a chest's, a furnace's, a dispenser's.
    Container,
}

/// The kind of slot, for what its Java class overrode.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SlotKind {
    /// `Slot`.
    Plain,
    /// `ResultSlot`: takes nothing; taking from it crafts.
    Result,
    /// `FurnaceResultSlot`: takes nothing; taking from it counts as crafting.
    FurnaceResult,
    /// The inventory menu's armour slot for this piece (0 helmet to 3 boots): one item, of that piece only (or a
    /// pumpkin on the head).
    Armor(i32),
}

/// See the module docs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slot {
    /// `slot`: its number in the container.
    pub slot: i32,
    pub container: SlotContainer,
    pub kind: SlotKind,
    /// Its place in the menu's list.
    pub index: i32,
    pub x: i32,
    pub y: i32,
}

impl Slot {
    /// `new Slot(container, slot, x, y)`.
    pub fn new(container: SlotContainer, slot: i32, x: i32, y: i32) -> Self {
        Slot { slot, container, kind: SlotKind::Plain, index: 0, x, y }
    }

    /// A slot of a kind other than the plain one.
    pub fn of_kind(kind: SlotKind, container: SlotContainer, slot: i32, x: i32, y: i32) -> Self {
        Slot { kind, ..Self::new(container, slot, x, y) }
    }

    /// `mayPlace(item)`.
    pub fn may_place(&self, item: &ItemStack) -> bool {
        match self.kind {
            SlotKind::Plain => true,
            SlotKind::Result | SlotKind::FurnaceResult => false,
            SlotKind::Armor(slot) => match item.get_item().and_then(|i| i.downcast_ref::<ArmorItem>()) {
                Some(armor) => armor.slot == slot,
                None => item.get_item().is_some_and(|i| i.id() == tile::PUMPKIN) && slot == 0,
            },
        }
    }

    /// `getMaxStackSize()` where the slot sets its own; otherwise the container's.
    pub fn own_max_stack_size(&self) -> Option<i32> {
        match self.kind {
            SlotKind::Armor(_) => Some(1),
            _ => None,
        }
    }

    /// `getNoItemIcon`: an item-atlas icon drawn in the slot while it is empty. No b1.7.3 slot has one.
    pub fn get_no_item_icon(&self) -> Option<Icon> {
        None
    }

    /// `isAt(container, index)` (the server's): whether it shows this slot of this container.
    pub fn is_at(&self, container: SlotContainer, index: i32) -> bool {
        container == self.container && index == self.slot
    }
}
