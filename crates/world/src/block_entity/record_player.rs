//! `world.level.tile.entity.RecordPlayerTileEntity`: the record in a jukebox (Java: `RecordPlayerTileEntity`).

use super::{BlockEntity, BlockEntityBase, block_entity_load, block_entity_save};
use pc_nbt::CompoundTag;
use std::any::Any;

/// See the module docs.
#[derive(Clone, Debug, Default)]
pub struct RecordPlayerBlockEntity {
    pub base: BlockEntityBase,
    /// `record`: the record's item id, or 0.
    pub record: i32,
}

impl RecordPlayerBlockEntity {
    pub fn new() -> Self {
        Self::default()
    }
}

impl BlockEntity for RecordPlayerBlockEntity {
    fn base(&self) -> &BlockEntityBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut BlockEntityBase {
        &mut self.base
    }

    fn save_id(&self) -> &'static str {
        "RecordPlayer"
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn load(&mut self, tag: &CompoundTag) {
        block_entity_load(&mut self.base, tag);
        self.record = tag.get_int("Record");
    }

    /// Writes `Record` only when there is one.
    fn save(&self, tag: &mut CompoundTag) {
        block_entity_save(self.save_id(), &self.base, tag);
        if self.record > 0 {
            tag.put_int("Record", self.record);
        }
    }
}
