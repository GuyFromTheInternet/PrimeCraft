//! `world.level.tile.entity.MusicTileEntity`: a note block's pitch, and the note it plays (Java: `MusicTileEntity`).

use super::{BlockEntity, BlockEntityBase, block_entity_load, block_entity_save};
use crate::level::Level;
use crate::material;
use pc_nbt::CompoundTag;
use std::any::Any;

/// See the module docs.
#[derive(Clone, Debug, Default)]
pub struct MusicBlockEntity {
    pub base: BlockEntityBase,
    /// `note`: the pitch, 0-24.
    pub note: i8,
    /// `on`: whether it is powered, so it plays once per rising edge.
    pub on: bool,
}

impl MusicBlockEntity {
    pub fn new() -> Self {
        Self::default()
    }

    /// `tune`: the next pitch, round to 0 after 24. The caller marks it changed (Java's `setChanged`), with
    /// [`crate::level::Level::tile_entity_changed_at`].
    pub fn tune(&mut self) {
        self.note = ((self.note as i32 + 1) % 25) as i8;
        self.base.changed = true;
    }

    /// `playNote`: with air above, a block event whose instrument comes from the material below.
    pub fn play_note(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        if *level.get_material(x, y + 1, z) == material::AIR {
            let m = level.get_material(x, y - 1, z);
            let mut b0 = 0;
            if *m == material::STONE {
                b0 = 1;
            }
            if *m == material::SAND {
                b0 = 2;
            }
            if *m == material::GLASS {
                b0 = 3;
            }
            if *m == material::WOOD {
                b0 = 4;
            }
            level.tile_event(x, y, z, b0, self.note as i32);
        }
    }
}

impl BlockEntity for MusicBlockEntity {
    fn base(&self) -> &BlockEntityBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut BlockEntityBase {
        &mut self.base
    }

    fn save_id(&self) -> &'static str {
        "Music"
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    /// Reads the pitch, held to 0-24.
    fn load(&mut self, tag: &CompoundTag) {
        block_entity_load(&mut self.base, tag);
        self.note = tag.get_byte("note");
        if self.note < 0 {
            self.note = 0;
        }
        if self.note > 24 {
            self.note = 24;
        }
    }

    fn save(&self, tag: &mut CompoundTag) {
        block_entity_save(self.save_id(), &self.base, tag);
        tag.put_byte("note", self.note);
    }
}
