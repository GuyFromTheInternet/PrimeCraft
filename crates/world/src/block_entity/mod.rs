//! `world.level.tile.entity.TileEntity`: the [`BlockEntity`] trait, its base data, its NBT, and the registry of save
//! ids. The block entities themselves (chests, furnaces, signs and the rest) are WP05's.
//!
//! # The design, for WP05
//!
//! A block entity is owned by its chunk ([`crate::chunk::LevelChunk::block_entities`]), keyed by its chunk-local
//! place in Java's `HashMap` order. The level keeps the places of the block entities that tick, in the order Java's
//! `tileEntityList` held them, and ticks each by taking it out of its chunk, calling [`BlockEntity::tick`] with the
//! level, and putting it back (the same take-out as entities). So a block entity has no `level` field: what Java
//! reached through `this.level` comes in as the `level` argument.
//!
//! [`BlockEntityBase`] holds `TileEntity`'s fields; every block entity embeds one. [`create`] is `loadStatic`'s
//! lookup from save id to class; WP05 fills it with the real classes in place of [`PlaceholderBlockEntity`].

use crate::level::Level;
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
}

impl BlockEntityBase {
    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        BlockEntityBase { x, y, z, removed: false, serial: 0 }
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
    // WP05: the real class for each id.
    IDS.iter().find(|&&known| known == id).map(|&id| Box::new(PlaceholderBlockEntity::new(id)) as Box<dyn BlockEntity>)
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

/// A block entity with only `TileEntity`'s data, standing in for each class until WP05 ports it. One read from a save
/// keeps the tag it was read from and writes it back, with its place put again, so that a chest's items or a sign's
/// text survive loading and saving (WP10).
#[derive(Clone, Debug)]
pub struct PlaceholderBlockEntity {
    base: BlockEntityBase,
    save_id: &'static str,
    /// The tag it was loaded from, if any.
    tag: Option<CompoundTag>,
}

impl PlaceholderBlockEntity {
    pub fn new(save_id: &'static str) -> Self {
        PlaceholderBlockEntity { base: BlockEntityBase::default(), save_id, tag: None }
    }

    /// The tag it was loaded from, if any.
    pub fn tag(&self) -> Option<&CompoundTag> {
        self.tag.as_ref()
    }
}

impl BlockEntity for PlaceholderBlockEntity {
    fn base(&self) -> &BlockEntityBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut BlockEntityBase {
        &mut self.base
    }

    fn save_id(&self) -> &'static str {
        self.save_id
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn load(&mut self, tag: &CompoundTag) {
        block_entity_load(&mut self.base, tag);
        self.tag = Some(tag.clone());
    }

    /// The tag it was loaded from, with `id`, `x`, `y` and `z` put again (they keep their places in the compound).
    fn save(&self, tag: &mut CompoundTag) {
        if let Some(kept) = &self.tag {
            *tag = kept.clone();
        }
        block_entity_save(self.save_id, &self.base, tag);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pc_nbt::CompoundTag;

    #[test]
    fn save_and_load_static() {
        let mut chest = PlaceholderBlockEntity::new("Chest");
        chest.base = BlockEntityBase::new(-5, 64, 1_000_000);
        let mut tag = CompoundTag::new();
        chest.save(&mut tag);
        assert_eq!(tag.get_string("id"), "Chest");
        let loaded = load_static(&tag).expect("known id");
        assert_eq!(loaded.save_id(), "Chest");
        assert_eq!(*loaded.base(), BlockEntityBase::new(-5, 64, 1_000_000));
        tag.put_string("id", "Hopper");
        assert!(load_static(&tag).is_none());
    }

    #[test]
    fn a_loaded_placeholder_keeps_its_tag() {
        let mut tag = CompoundTag::new();
        tag.put_string("Text1", "hello");
        tag.put_string("id", "Sign");
        tag.put_int("x", 3);
        tag.put_int("y", 70);
        tag.put_int("z", -9);
        tag.put_string("Text2", "");
        let mut sign = load_static(&tag).expect("known id");
        let mut saved = CompoundTag::new();
        sign.save(&mut saved);
        assert_eq!(pc_nbt::write("", &saved).unwrap(), pc_nbt::write("", &tag).unwrap());
        sign.base_mut().x = 19;
        let mut moved = CompoundTag::new();
        sign.save(&mut moved);
        assert_eq!(moved.get_int("x"), 19);
        assert_eq!(moved.get_string("Text1"), "hello");
    }
}
