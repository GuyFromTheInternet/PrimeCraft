//! `world.level.tile.entity.TileEntity`: the [`BlockEntity`] trait, its base data, its NBT, the registry of save
//! ids, and one module per block entity class.
//!
//! # The design
//!
//! A block entity is owned by its chunk ([`crate::chunk::LevelChunk::block_entities`]), keyed by its chunk-local
//! place in Java's `HashMap` order. The level keeps the places of the block entities that tick, in the order Java's
//! `tileEntityList` held them, and ticks each by taking it out of its chunk, calling [`BlockEntity::tick`] with the
//! level, and putting it back (the same take-out as entities). So a block entity has no `level` field: what Java
//! reached through `this.level` comes in as the `level` argument.
//!
//! [`BlockEntityBase`] holds `TileEntity`'s fields; every block entity embeds one. [`create`] is `loadStatic`'s
//! lookup from save id to class.
//!
//! `setChanged` told the level at once (`tileEntityChanged`: the chunk is unsaved, and the server sends the block
//! entity to the players near it). Code that holds a block entity in its chunk cannot reach the level, so the
//! containers' `setChanged` sets [`BlockEntityBase::changed`] instead, and the level tells its listeners after the
//! block entity's next tick (every placed block entity is listed to tick, as in Java), or at once where the caller
//! asks with [`Level::tile_entity_changed_at`].

pub mod chest;
pub(crate) mod container;
pub mod dispenser;
pub mod furnace;
pub mod mob_spawner;
pub mod music;
pub mod piston_piece;
pub mod record_player;
pub mod sign;

pub use chest::ChestBlockEntity;
pub use dispenser::DispenserBlockEntity;
pub use furnace::FurnaceBlockEntity;
pub use mob_spawner::MobSpawnerBlockEntity;
pub use music::MusicBlockEntity;
pub use piston_piece::PistonPieceBlockEntity;
pub use record_player::RecordPlayerBlockEntity;
pub use sign::SignBlockEntity;

use crate::entity::Entity;
use crate::level::{Level, LevelSource};
use pc_nbt::CompoundTag;
use std::any::Any;

/// `TileEntity`'s fields, but `level`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BlockEntityBase {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    /// `removed`: it has left the level and stops ticking.
    pub removed: bool,
    /// Which block entity this is, for the level's list of those that tick (Java held the object itself there).
    /// 0 until the level first lists it.
    pub serial: u64,
    /// `setChanged` was called where the level could not be told; the level tells its listeners after the next tick
    /// (see the module docs). Not saved.
    pub changed: bool,
}

impl BlockEntityBase {
    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        BlockEntityBase { x, y, z, removed: false, serial: 0, changed: false }
    }

    /// `distanceToSqr`: from the block's centre.
    pub fn distance_to_sqr(&self, x_player: f64, y_player: f64, z_player: f64) -> f64 {
        let xd = self.x as f64 + 0.5 - x_player;
        let yd = self.y as f64 + 0.5 - y_player;
        let zd = self.z as f64 + 0.5 - z_player;
        xd * xd + yd * yd + zd * zd
    }
}

/// `TileEntity`'s virtual methods. See the module docs.
pub trait BlockEntity: Any + Send + Sync {
    fn base(&self) -> &BlockEntityBase;

    fn base_mut(&mut self) -> &mut BlockEntityBase;

    /// The id it saves under: `classIdMap.get(getClass())`.
    fn save_id(&self) -> &'static str;

    fn as_any(&self) -> &dyn Any;

    fn as_any_mut(&mut self) -> &mut dyn Any;

    /// Reads `x`, `y` and `z`. Subclasses read their own data after calling [`block_entity_load`].
    fn load(&mut self, tag: &CompoundTag) {
        block_entity_load(self.base_mut(), tag);
    }

    /// Writes `id`, `x`, `y` and `z`. Subclasses write their own data after calling [`block_entity_save`].
    fn save(&self, tag: &mut CompoundTag) {
        block_entity_save(self.save_id(), self.base(), tag);
    }

    fn tick(&mut self, level: &mut Level) {
        let _ = level;
    }
}

impl dyn BlockEntity {
    pub fn is_removed(&self) -> bool {
        self.base().removed
    }

    pub fn set_removed(&mut self) {
        self.base_mut().removed = true;
    }

    pub fn clear_removed(&mut self) {
        self.base_mut().removed = false;
    }

    /// `getData()`: the data of its block.
    pub fn get_data(&self, level: &Level) -> i32 {
        let b = self.base();
        level.get_data(b.x, b.y, b.z)
    }

    /// `setChanged()`: tells the level, which marks the chunk unsaved and tells its listeners.
    pub fn set_changed(&self, level: &mut Level) {
        let b = self.base();
        level.tile_entity_changed(b.x, b.y, b.z, self);
    }

    pub fn downcast_ref<T: BlockEntity>(&self) -> Option<&T> {
        self.as_any().downcast_ref::<T>()
    }

    pub fn downcast_mut<T: BlockEntity>(&mut self) -> Option<&mut T> {
        self.as_any_mut().downcast_mut::<T>()
    }
}

/// `TileEntity.load`.
pub fn block_entity_load(base: &mut BlockEntityBase, tag: &CompoundTag) {
    base.x = tag.get_int("x");
    base.y = tag.get_int("y");
    base.z = tag.get_int("z");
}

/// `TileEntity.save`.
pub fn block_entity_save(id: &str, base: &BlockEntityBase, tag: &mut CompoundTag) {
    tag.put_string("id", id);
    tag.put_int("x", base.x);
    tag.put_int("y", base.y);
    tag.put_int("z", base.z);
}

/// The save ids, in the order `TileEntity`'s static block registered them.
pub const IDS: [&str; 8] = ["Furnace", "Chest", "RecordPlayer", "Trap", "Sign", "MobSpawner", "Music", "Piston"];

/// The block entity a save id names, new and empty: `idClassMap.get(id).newInstance()`.
pub fn create(id: &str) -> Option<Box<dyn BlockEntity>> {
    Some(match id {
        "Furnace" => Box::new(FurnaceBlockEntity::new()),
        "Chest" => Box::new(ChestBlockEntity::new()),
        "RecordPlayer" => Box::new(RecordPlayerBlockEntity::new()),
        "Trap" => Box::new(DispenserBlockEntity::new()),
        "Sign" => Box::new(SignBlockEntity::new()),
        "MobSpawner" => Box::new(MobSpawnerBlockEntity::new()),
        "Music" => Box::new(MusicBlockEntity::new()),
        "Piston" => Box::new(PistonPieceBlockEntity::default()),
        _ => return None,
    })
}

/// `stillValid(player)` of the containers: `entity` is still the block entity at its place, and the player is within
/// 8 blocks of the block's centre.
pub(crate) fn still_valid<T: BlockEntity>(entity: &T, level: &Level, player: &dyn Entity) -> bool {
    let b = entity.base();
    let here = LevelSource::get_tile_entity(level, b.x, b.y, b.z)
        .is_some_and(|e| std::ptr::addr_eq(e as *const dyn BlockEntity, entity as *const T));
    here && !(player.base().distance_to_sqr_xyz(b.x as f64 + 0.5, b.y as f64 + 0.5, b.z as f64 + 0.5) > 64.0)
}

/// `TileEntity.loadStatic`: the block entity a tag describes, loaded, or `None` (with a warning) for an unknown id.
pub fn load_static(tag: &CompoundTag) -> Option<Box<dyn BlockEntity>> {
    let id = tag.get_string("id");
    match create(id) {
        Some(mut entity) => {
            entity.load(tag);
            Some(entity)
        }
        None => {
            tracing::warn!("Skipping TileEntity with id {id}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pc_nbt::CompoundTag;

    #[test]
    fn save_and_load_static() {
        for id in IDS {
            let mut entity = create(id).expect("known id");
            *entity.base_mut() = BlockEntityBase::new(-5, 64, 1_000_000);
            let mut tag = CompoundTag::new();
            entity.save(&mut tag);
            assert_eq!(tag.get_string("id"), id);
            let loaded = load_static(&tag).expect("known id");
            assert_eq!(loaded.save_id(), id);
            assert_eq!(*loaded.base(), BlockEntityBase::new(-5, 64, 1_000_000));
            let mut again = CompoundTag::new();
            loaded.save(&mut again);
            assert_eq!(pc_nbt::write("", &again).unwrap(), pc_nbt::write("", &tag).unwrap(), "{id}");
        }
        let mut tag = CompoundTag::new();
        tag.put_string("id", "Hopper");
        assert!(load_static(&tag).is_none());
    }

    #[test]
    fn a_sign_keeps_its_lines() {
        let mut tag = CompoundTag::new();
        tag.put_string("Text1", "hello");
        tag.put_string("id", "Sign");
        tag.put_int("x", 3);
        tag.put_int("y", 70);
        tag.put_int("z", -9);
        tag.put_string("Text2", "");
        let mut sign = load_static(&tag).expect("known id");
        sign.base_mut().x = 19;
        let mut moved = CompoundTag::new();
        sign.save(&mut moved);
        assert_eq!(moved.len(), 8);
        assert_eq!(moved.get_int("x"), 19);
        assert_eq!(moved.get_string("Text1"), "hello");
    }
}
