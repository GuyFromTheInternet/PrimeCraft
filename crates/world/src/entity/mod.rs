//! `world.entity`: every entity, from dropped items to players.
//!
//! # How the classes are ported
//!
//! Entities live in the level's arena ([`crate::level::EntityArena`]), keyed by [`EntityId`] (b1.7.3's entity id). The
//! level ticks one by taking it out of the arena, calling [`Entity::tick`] with the level borrowed mutably, and putting
//! it back. While it is out, the arena does not have it: an entity looking itself up by id finds nothing, and a search
//! of the level skips it (Java's searches excluded the entity asking, which is nearly always the one acting). A Java
//! field holding another entity (`riding`, `rider`, a target, an owner) is an `Option<EntityId>`, looked up when used,
//! and [`crate::level::Level::with_entity`] takes another entity out to act on it. An entity that has left the level
//! is still found by id for a while, removed, as Java's references still reached the removed object (see
//! [`crate::level::EntityArena`]).
//!
//! Java's class tree becomes data structs that embed their parent and deref to it ([`EntityBase`] ← [`MobBase`] ←
//! [`PathfinderMobBase`] ← [`MonsterBase`], and [`MobBase`] ← [`PlayerBase`]), traits for the classes in between
//! ([`Entity`], [`Mob`], [`PathfinderMob`], [`Monster`], [`Player`]) whose provided methods dispatch to the middle class
//! that overrode a method, and `entity_*`, `mob_*` and the like: the Java bodies, which a class calls as `super`.

pub mod animal;
pub mod entity;
pub mod entity_io;
pub mod flying_mob;
pub mod item;
pub mod kind;
pub mod level_entity;
pub mod lightning;
pub mod mob;
pub mod mob_category;
pub mod monster;
pub mod painting;
pub mod pathfinder_mob;
pub mod player;
pub mod projectile;
pub mod synched_entity_data;

pub use entity::{Entity, EntityBase, Source};
pub use kind::{EntityClass, EntityKind};
pub use mob::{Mob, MobBase};
pub use mob_category::MobCategory;
pub use monster::{Monster, MonsterBase};
pub use pathfinder_mob::{PathfinderMob, PathfinderMobBase};
pub use pc_core::EntityId;
pub use player::{Player, PlayerBase};
pub use synched_entity_data::SynchedEntityData;

/// Implements `Deref` and `DerefMut` from an entity struct to the base struct it embeds, so its fields read as Java's
/// inherited fields did: `entity_deref!(Zombie, monster, MonsterBase)`.
#[macro_export]
macro_rules! entity_deref {
    ($ty:ty, $field:tt, $target:ty) => {
        impl ::std::ops::Deref for $ty {
            type Target = $target;

            fn deref(&self) -> &$target {
                &self.$field
            }
        }

        impl ::std::ops::DerefMut for $ty {
            fn deref_mut(&mut self) -> &mut $target {
                &mut self.$field
            }
        }
    };
}

/// An entity that is only its base, with a player's box: for tests that need some entity.
#[derive(Clone, Debug)]
pub struct PlaceholderEntity {
    pub entity: EntityBase,
}

entity_deref!(PlaceholderEntity, entity, EntityBase);

impl PlaceholderEntity {
    pub fn new(id: EntityId, x: f64, y: f64, z: f64) -> Self {
        let mut entity = EntityBase::new(id);
        entity.set_size(0.6, 1.8);
        entity.x = x;
        entity.y = y;
        entity.z = z;
        entity.bb = pc_core::Aabb::new(x - 0.3, y, z - 0.3, x + 0.3, y + 1.8, z + 0.3);
        PlaceholderEntity { entity }
    }
}

impl Entity for PlaceholderEntity {
    crate::entity_common!(EntityKind::Other);
}
