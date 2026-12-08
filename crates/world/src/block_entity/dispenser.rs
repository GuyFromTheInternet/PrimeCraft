//! `world.level.tile.entity.DispenserTileEntity`: a dispenser's 9 slots, and its own random for picking what to fire
//! (Java: `DispenserTileEntity`).

use super::{BlockEntity, BlockEntityBase, block_entity_load, block_entity_save, container};
use crate::entity::Entity;
use crate::item::ItemStack;
use crate::level::Level;
use pc_core::{JavaRandom, randoms};
use pc_nbt::CompoundTag;
use std::any::Any;

/// See the module docs.
#[derive(Clone, Debug)]
pub struct DispenserBlockEntity {
    pub base: BlockEntityBase,
    items: Vec<Option<ItemStack>>,
    /// `random`: `util.Randoms.next(0x44)`, made with the object (a loaded dispenser gets a new one). Public so a
    /// test can seed it, as Java's reference program does by reflection.
    pub random: JavaRandom,
}

impl Default for DispenserBlockEntity {
    fn default() -> Self {
        Self::new()
    }
}

impl DispenserBlockEntity {
    pub fn new() -> Self {
        DispenserBlockEntity { base: BlockEntityBase::default(), items: vec![None; 9], random: randoms::next(0x44) }
    }

    pub fn get_container_size(&self) -> i32 {
        9
    }

    pub fn get_item(&self, slot: i32) -> Option<&ItemStack> {
        container::get(&self.items, slot)
    }

    pub fn remove_item(&mut self, slot: i32, count: i32) -> Option<ItemStack> {
        let taken = container::remove_item(&mut self.items, slot, count);
        if taken.is_some() {
            self.set_changed();
        }
        taken
    }

    /// `removeRandomItem`: one item from a slot picked by reservoir sampling over the filled slots, with this
    /// dispenser's random.
    pub fn remove_random_item(&mut self) -> Option<ItemStack> {
        let mut slot = -1;
        let mut odds = 1;
        for i in 0..self.items.len() {
            if self.items[i].is_some() {
                let n = self.random.next_int_bounded(odds);
                odds += 1;
                if n == 0 {
                    slot = i as i32;
                }
            }
        }
        if slot >= 0 { self.remove_item(slot, 1) } else { None }
    }

    pub fn set_item(&mut self, slot: i32, item: Option<ItemStack>) {
        let max = self.get_max_stack_size();
        container::set_item(&mut self.items, slot, item, max);
        self.set_changed();
    }

    pub fn get_name(&self) -> &'static str {
        "Trap"
    }

    pub fn get_max_stack_size(&self) -> i32 {
        64
    }

    /// `setChanged`: the level hears of it at the next block entity tick (see [`BlockEntityBase::changed`]).
    pub fn set_changed(&mut self) {
        self.base.changed = true;
    }

    pub fn still_valid(&self, level: &Level, player: &dyn Entity) -> bool {
        super::still_valid(self, level, player)
    }
}

container::impl_container!(DispenserBlockEntity);

impl BlockEntity for DispenserBlockEntity {
    fn base(&self) -> &BlockEntityBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut BlockEntityBase {
        &mut self.base
    }

    fn save_id(&self) -> &'static str {
        "Trap"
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
