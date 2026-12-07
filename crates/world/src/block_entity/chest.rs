//! `world.level.tile.entity.ChestTileEntity`: a chest's 27 slots (Java: `ChestTileEntity`).

use super::{BlockEntity, BlockEntityBase, block_entity_load, block_entity_save, container};
use crate::entity::Entity;
use crate::item::ItemStack;
use crate::level::Level;
use pc_nbt::CompoundTag;
use std::any::Any;

/// See the module docs.
#[derive(Clone, Debug)]
pub struct ChestBlockEntity {
    pub base: BlockEntityBase,
    /// `items`. A new chest has 36 slots and a loaded one 27, as in Java (its field started at 36, `load` made 27);
    /// the menu uses the first 27 either way.
    items: Vec<Option<ItemStack>>,
}

impl Default for ChestBlockEntity {
    fn default() -> Self {
        Self::new()
    }
}

impl ChestBlockEntity {
    pub fn new() -> Self {
        ChestBlockEntity { base: BlockEntityBase::default(), items: vec![None; 36] }
    }

    pub fn get_container_size(&self) -> i32 {
        27
    }

    pub fn get_item(&self, slot: i32) -> Option<&ItemStack> {
        container::get(&self.items, slot)
    }

    /// `removeItem`: marks the chest changed when it takes something.
    pub fn remove_item(&mut self, slot: i32, count: i32) -> Option<ItemStack> {
        let taken = container::remove_item(&mut self.items, slot, count);
        if taken.is_some() {
            self.set_changed();
        }
        taken
    }

    /// `setItem`: marks the chest changed.
    pub fn set_item(&mut self, slot: i32, item: Option<ItemStack>) {
        let max = self.get_max_stack_size();
        container::set_item(&mut self.items, slot, item, max);
        self.set_changed();
    }

    pub fn get_name(&self) -> &'static str {
        "Chest"
    }

    pub fn get_max_stack_size(&self) -> i32 {
        64
    }

    /// `setChanged`: the level hears of it at the chest's next block entity tick (see [`BlockEntityBase::changed`]).
    pub fn set_changed(&mut self) {
        self.base.changed = true;
    }

    /// `stillValid(player)`: this chest is still the block entity at its place, and the player within 8 blocks of its
    /// centre.
    pub fn still_valid(&self, level: &Level, player: &dyn Entity) -> bool {
        super::still_valid(self, level, player)
    }
}

container::impl_container!(ChestBlockEntity);

impl BlockEntity for ChestBlockEntity {
    fn base(&self) -> &BlockEntityBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut BlockEntityBase {
        &mut self.base
    }

    fn save_id(&self) -> &'static str {
        "Chest"
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn load(&mut self, tag: &CompoundTag) {
        block_entity_load(&mut self.base, tag);
        self.items = container::load_items(tag, self.get_container_size() as usize, true);
    }

    fn save(&self, tag: &mut CompoundTag) {
        block_entity_save(self.save_id(), &self.base, tag);
        tag.put_list("Items", container::save_items(&self.items));
    }
}
