//! `world.SimpleContainer`: a named row of slots with nothing behind it. The client shows a chest or a chest minecart
//! the server opened with one of these.

use super::container::{Container, remove_from_slot};
use super::container_listener::SimpleContainerListener;
use crate::entity::Entity;
use crate::item::ItemStack;
use crate::level::Level;

/// See the module docs.
pub struct SimpleContainer {
    name: String,
    size: i32,
    items: Vec<Option<ItemStack>>,
    /// `listeners`, told of every change. b1.7.3 never adds one (the field stays null there).
    pub listeners: Vec<Box<dyn SimpleContainerListener>>,
}

impl SimpleContainer {
    /// `new SimpleContainer(name, size)`.
    pub fn new(name: impl Into<String>, size: i32) -> Self {
        SimpleContainer { name: name.into(), size, items: vec![None; size.max(0) as usize], listeners: Vec::new() }
    }
}

impl Container for SimpleContainer {
    fn get_container_size(&self) -> i32 {
        self.size
    }

    fn get_item(&self, slot: i32) -> Option<&ItemStack> {
        self.items[slot as usize].as_ref()
    }

    fn get_item_mut(&mut self, slot: i32) -> Option<&mut ItemStack> {
        self.items[slot as usize].as_mut()
    }

    fn remove_item(&mut self, slot: i32, count: i32) -> Option<ItemStack> {
        let taken = remove_from_slot(&mut self.items[slot as usize], count)?;
        self.set_changed();
        Some(taken)
    }

    /// `setItem`: a stack over the container's limit is cut down to it.
    fn set_item(&mut self, slot: i32, item: Option<ItemStack>) {
        let max = self.get_max_stack_size();
        self.items[slot as usize] = item.map(|mut item| {
            if item.count > max {
                item.count = max;
            }
            item
        });
        self.set_changed();
    }

    fn get_name(&self) -> &str {
        &self.name
    }

    fn get_max_stack_size(&self) -> i32 {
        64
    }

    fn set_changed(&mut self) {
        let mut listeners = std::mem::take(&mut self.listeners);
        for listener in &mut listeners {
            listener.container_changed(self);
        }
        self.listeners = listeners;
    }

    fn still_valid(&self, level: &Level, player: &dyn Entity) -> bool {
        let _ = (level, player);
        true
    }
}
