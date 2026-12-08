//! `world.inventory.ResultContainer`: the one slot that shows what the crafting grid makes.

use super::container::Container;
use crate::entity::Entity;
use crate::item::ItemStack;
use crate::level::Level;

/// See the module docs.
#[derive(Clone, Debug, Default)]
pub struct ResultContainer {
    items: [Option<ItemStack>; 1],
}

impl ResultContainer {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Container for ResultContainer {
    fn get_container_size(&self) -> i32 {
        1
    }

    fn get_item(&self, slot: i32) -> Option<&ItemStack> {
        self.items[slot as usize].as_ref()
    }

    fn get_item_mut(&mut self, slot: i32) -> Option<&mut ItemStack> {
        self.items[slot as usize].as_mut()
    }

    /// `removeItem`: the whole stack, whatever `count` asks for.
    fn remove_item(&mut self, slot: i32, count: i32) -> Option<ItemStack> {
        let _ = count;
        self.items[slot as usize].take()
    }

    fn set_item(&mut self, slot: i32, item: Option<ItemStack>) {
        self.items[slot as usize] = item;
    }

    fn get_name(&self) -> &str {
        "Result"
    }

    fn get_max_stack_size(&self) -> i32 {
        64
    }

    fn set_changed(&mut self) {}

    fn still_valid(&self, level: &Level, player: &dyn Entity) -> bool {
        let _ = (level, player);
        true
    }
}
