//! The seam for `world.entity.Entity` (WP07): the [`Entity`] trait with what the level and blocks ask of an entity,
//! and [`EntityBase`], the fields of `Entity` the level reads and writes. WP07 ports `Entity` and its classes, and
//! widens both.
//!
//! # The design, for WP07
//!
//! Entities live in the level's arena ([`crate::level::EntityArena`]), keyed by [`EntityId`] (b1.7.3's entity id).
//! The level ticks one by taking it out of the arena, calling [`Entity::tick`] with the level borrowed mutably, and
//! putting it back. While it is out, the arena does not have it: an entity looking itself up by id finds nothing, and
//! a search of the level skips it (Java's searches excluded the entity asking, which is nearly always the one acting).
//! A Java field holding another entity (`riding`, `rider`, a target) is an `Option<EntityId>`, looked up when used.

use crate::level::Level;
use pc_core::{Aabb, EntityId};
use std::any::Any;

/// `Entity`'s fields that the level uses: place, last tick's place, rotation, box, chunk section, riding, removal.
#[derive(Clone, Debug)]
pub struct EntityBase {
    pub id: EntityId,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// `xOld` and the rest: the place at the start of the tick.
    pub x_old: f64,
    pub y_old: f64,
    pub z_old: f64,
    pub y_rot: f32,
    pub x_rot: f32,
    pub y_rot_o: f32,
    pub x_rot_o: f32,
    pub bb: Aabb,
    pub height_offset: f32,
    pub removed: bool,
    /// `inChunk`, `xChunk`, `yChunk`, `zChunk`: the chunk section it is listed in.
    pub in_chunk: bool,
    pub x_chunk: i32,
    pub y_chunk: i32,
    pub z_chunk: i32,
    pub riding: Option<EntityId>,
    pub rider: Option<EntityId>,
    /// Whether it keeps blocks from being placed where it is.
    pub blocks_building: bool,
}

impl EntityBase {
    pub fn new(id: EntityId) -> Self {
        EntityBase {
            id,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            x_old: 0.0,
            y_old: 0.0,
            z_old: 0.0,
            y_rot: 0.0,
            x_rot: 0.0,
            y_rot_o: 0.0,
            x_rot_o: 0.0,
            bb: Aabb::new(0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
            height_offset: 0.0,
            removed: false,
            in_chunk: false,
            x_chunk: 0,
            y_chunk: 0,
            z_chunk: 0,
            riding: None,
            rider: None,
            blocks_building: false,
        }
    }
}

/// What the level and blocks ask of an entity. WP07 ports `Entity` behind it.
pub trait Entity: Any + Send + Sync {
    fn base(&self) -> &EntityBase;

    fn base_mut(&mut self) -> &mut EntityBase;

    fn as_any(&self) -> &dyn Any;

    fn as_any_mut(&mut self) -> &mut dyn Any;

    /// One tick of its own, while out of the arena.
    fn tick(&mut self, level: &mut Level) {
        let _ = level;
    }

    /// `rideTick`: a tick while riding another entity.
    fn ride_tick(&mut self, level: &mut Level) {
        self.tick(level);
    }

    /// `remove()`.
    fn remove(&mut self) {
        self.base_mut().removed = true;
    }

    /// `getCollideBox`: the box others collide with (boats, minecarts), or none.
    fn get_collide_box(&self) -> Option<Aabb> {
        None
    }

    /// `getCollideAgainstBox(other)`: the box this entity collides with when moving into `other`, or none.
    fn get_collide_against_box(&self, other: &dyn Entity) -> Option<Aabb> {
        let _ = other;
        None
    }

    fn is_player(&self) -> bool {
        false
    }

    /// `Player.canDestroy(tile)`: whether its tool harvests the block.
    fn can_destroy(&self, tile: i32) -> bool {
        let _ = tile;
        true
    }

    /// `Player.getDestroySpeed(tile)`: how fast it digs the block.
    fn get_destroy_speed(&self, tile: i32) -> f32 {
        let _ = tile;
        1.0
    }
}

impl dyn Entity {
    #[inline]
    pub fn id(&self) -> EntityId {
        self.base().id
    }

    pub fn downcast_ref<T: Entity>(&self) -> Option<&T> {
        self.as_any().downcast_ref::<T>()
    }

    pub fn downcast_mut<T: Entity>(&mut self) -> Option<&mut T> {
        self.as_any_mut().downcast_mut::<T>()
    }
}

/// An entity that is only its base: for tests, and a stand-in until WP07's classes exist.
#[derive(Clone, Debug)]
pub struct PlaceholderEntity {
    pub base: EntityBase,
}

impl PlaceholderEntity {
    pub fn new(id: EntityId, x: f64, y: f64, z: f64) -> Self {
        let mut base = EntityBase::new(id);
        base.x = x;
        base.y = y;
        base.z = z;
        base.bb = Aabb::new(x - 0.3, y, z - 0.3, x + 0.3, y + 1.8, z + 0.3);
        PlaceholderEntity { base }
    }
}

impl Entity for PlaceholderEntity {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut EntityBase {
        &mut self.base
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
