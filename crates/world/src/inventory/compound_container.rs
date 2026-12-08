//! `world.CompoundContainer`: two containers shown as one, the first's slots then the second's (the double chest,
//! "Large chest").
//!
//! Its two halves are [`ContainerRef`]s, so it reads them through the level as a menu does.

use super::container::ContainerRef;
use crate::entity::Entity;
use crate::item::ItemStack;
use crate::level::Level;

/// See the module docs.
#[derive(Debug)]
pub struct CompoundContainer {
    name: String,
    c1: ContainerRef,
    c2: ContainerRef,
}

impl CompoundContainer {
    /// `new CompoundContainer(name, c1, c2)`.
    pub fn new(name: impl Into<String>, c1: ContainerRef, c2: ContainerRef) -> Self {
        CompoundContainer { name: name.into(), c1, c2 }
    }

    /// `getContainerSize`.
    pub fn get_container_size(&self, level: &Level) -> i32 {
        self.c1.get_container_size(level) + self.c2.get_container_size(level)
    }

    /// `getName`.
    pub fn get_name(&self) -> &str {
        &self.name
    }

    /// `getItem(slot)`.
    pub fn get_item<'a>(&'a self, level: &'a Level, slot: i32) -> Option<&'a ItemStack> {
        let size = self.c1.get_container_size(level);
        if slot >= size { self.c2.get_item(level, slot - size) } else { self.c1.get_item(level, slot) }
    }

    /// The stack in a slot, to change in place.
    pub fn get_item_mut<'a>(&'a mut self, level: &'a mut Level, slot: i32) -> Option<&'a mut ItemStack> {
        let size = self.c1.get_container_size(level);
        if slot >= size { self.c2.get_item_mut(level, slot - size) } else { self.c1.get_item_mut(level, slot) }
    }

    /// `removeItem(slot, count)`.
    pub fn remove_item(&mut self, level: &mut Level, slot: i32, count: i32) -> Option<ItemStack> {
        let size = self.c1.get_container_size(level);
        if slot >= size {
            self.c2.remove_item(level, slot - size, count)
        } else {
            self.c1.remove_item(level, slot, count)
        }
    }

    /// `setItem(slot, item)`.
    pub fn set_item(&mut self, level: &mut Level, slot: i32, item: Option<ItemStack>) {
        let size = self.c1.get_container_size(level);
        if slot >= size {
            self.c2.set_item(level, slot - size, item);
        } else {
            self.c1.set_item(level, slot, item);
        }
    }

    /// `getMaxStackSize`: the first half's.
    pub fn get_max_stack_size(&self, level: &Level) -> i32 {
        self.c1.get_max_stack_size(level)
    }

    /// `setChanged`: both halves.
    pub fn set_changed(&mut self, level: &mut Level) {
        self.c1.set_changed(level);
        self.c2.set_changed(level);
    }

    /// `stillValid(player)`: both halves are.
    pub fn still_valid(&self, level: &Level, player: &dyn Entity) -> bool {
        self.c1.still_valid(level, player) && self.c2.still_valid(level, player)
    }
}
