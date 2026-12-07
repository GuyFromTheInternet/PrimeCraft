//! Entities in saves, until WP07 ports them: the parts of `world.entity.EntityIO` and `Entity`'s NBT that loading and
//! saving a chunk need.
//!
//! WP07: `EntityIO.loadStatic` and `Entity.save` become pc_world's `entity_io` and the entity classes. Until then an
//! entity read from a chunk is a [`StoredEntity`]: it keeps its tag as it was read and writes it back unchanged, and
//! it stands in the level and its chunk at the place the tag gives. The checks [`check_entity_tag`] makes are the ones
//! `Entity.load` throws on, so a chunk that b1.7.3 failed to load fails here too.

use pc_core::{Aabb, EntityId};
use pc_nbt::{CompoundTag, NbtError};
use pc_world::entity::{Entity, EntityBase};
use std::any::Any;
use std::sync::atomic::{AtomicI32, Ordering};

/// The ids `EntityIO` can make an entity from, in the order its static block registered them. `Mob` and `Monster`
/// are registered too, but are abstract: making one fails, and `loadStatic` skips the tag.
pub const ENTITY_IDS: [&str; 22] = [
    "Arrow",
    "Snowball",
    "Item",
    "Painting",
    "Creeper",
    "Skeleton",
    "Spider",
    "Giant",
    "Zombie",
    "Slime",
    "Ghast",
    "PigZombie",
    "Pig",
    "Sheep",
    "Cow",
    "Chicken",
    "Squid",
    "Wolf",
    "PrimedTnt",
    "FallingSand",
    "Minecart",
    "Boat",
];

/// The id `EntityIO` would make an entity from, if it can.
pub fn known_id(id: &str) -> Option<&'static str> {
    ENTITY_IDS.iter().copied().find(|&known| known == id)
}

/// What `EntityIO.loadStatic` does with a tag: `Ok(true)` if it makes an entity, `Ok(false)` if it skips the tag
/// ("Skipping Entity with id ..."), and an error where `Entity.load` throws, which fails the whole chunk.
pub fn check_entity_tag(tag: &CompoundTag) -> Result<bool, NbtError> {
    // WP07: the subclasses' readAdditionalSaveData can throw too.
    let id = tag.try_get_string("id")?;
    if known_id(id).is_none() {
        tracing::info!("Skipping Entity with id {id}");
        return Ok(false);
    }
    let pos = tag.try_get_list("Pos")?;
    let motion = tag.try_get_list("Motion")?;
    let rotation = tag.try_get_list("Rotation")?;
    for i in 0..3 {
        motion.try_get_double(i)?;
    }
    for i in 0..3 {
        pos.try_get_double(i)?;
    }
    for i in 0..2 {
        rotation.try_get_float(i)?;
    }
    tag.try_get_float("FallDistance")?;
    tag.try_get_short("Fire")?;
    tag.try_get_short("Air")?;
    tag.try_get_boolean("OnGround")?;
    Ok(true)
}

/// Ids for stored entities. WP07: entities take theirs from `Entity.entityCounter`; these start high so as not to
/// meet the ids of entities made in tests.
static NEXT_ID: AtomicI32 = AtomicI32::new(1 << 30);

/// An entity read from a save, kept as its tag until WP07 ports the classes. See the module docs.
#[derive(Clone, Debug)]
pub struct StoredEntity {
    pub base: EntityBase,
    /// The tag it was read from, written back as it is.
    pub tag: CompoundTag,
    /// Its `EntityIO` id.
    pub save_id: &'static str,
}

impl StoredEntity {
    /// The entity a tag that [`check_entity_tag`] passed describes, placed as `Entity.load` places it.
    fn from_tag(save_id: &'static str, tag: CompoundTag) -> Self {
        let mut base = EntityBase::new(EntityId(NEXT_ID.fetch_add(1, Ordering::Relaxed)));
        let pos = tag.get_list("Pos");
        let rotation = tag.get_list("Rotation");
        let (x, y, z) = (pos.get_double(0), pos.get_double(1), pos.get_double(2));
        (base.x, base.y, base.z) = (x, y, z);
        (base.x_old, base.y_old, base.z_old) = (x, y, z);
        base.y_rot = rotation.get_float(0);
        base.x_rot = rotation.get_float(1);
        base.y_rot_o = base.y_rot;
        base.x_rot_o = base.x_rot;
        // WP07: each class's width and height give the box.
        base.bb = Aabb::new(x, y, z, x, y, z);
        StoredEntity { base, tag, save_id }
    }
}

impl Entity for StoredEntity {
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

/// `EntityIO.loadStatic(tag, level)` for a tag [`check_entity_tag`] passed: the entity, or `None` for a skipped id.
pub fn load_entity(tag: CompoundTag) -> Option<Box<dyn Entity>> {
    // WP07: EntityIo::load_static.
    let id = known_id(tag.get_string("id"))?;
    Some(Box::new(StoredEntity::from_tag(id, tag)))
}

/// `Entity.save(tag)`: the entity's tag, or `None` where Java returned false (it is removed, or has no save id, as a
/// player has none).
pub fn save_entity(entity: &dyn Entity) -> Option<CompoundTag> {
    if entity.base().removed {
        return None;
    }
    // WP07: the real classes' save.
    let stored = entity.downcast_ref::<StoredEntity>()?;
    Some(stored.tag.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use pc_nbt::ListTag;

    fn zombie() -> CompoundTag {
        let mut tag = CompoundTag::new();
        tag.put_string("id", "Zombie");
        tag.put_list("Pos", ListTag::Double(vec![1.5, 64.0, -2.5]));
        tag.put_list("Motion", ListTag::Double(vec![0.0, 0.0, 0.0]));
        tag.put_list("Rotation", ListTag::Float(vec![90.0, 0.0]));
        tag.put_float("FallDistance", 0.0);
        tag.put_short("Fire", -1);
        tag.put_short("Air", 300);
        tag.put_boolean("OnGround", true);
        tag
    }

    #[test]
    fn loads_and_saves_a_tag_unchanged() {
        let tag = zombie();
        assert!(check_entity_tag(&tag).unwrap());
        let mut e = load_entity(tag.clone()).unwrap();
        assert_eq!((e.base().x, e.base().y, e.base().z), (1.5, 64.0, -2.5));
        assert_eq!(e.base().y_rot, 90.0);
        let saved = save_entity(&*e).unwrap();
        assert_eq!(pc_nbt::write("", &saved).unwrap(), pc_nbt::write("", &tag).unwrap());
        e.remove();
        assert!(save_entity(&*e).is_none());
    }

    #[test]
    fn skips_and_fails_as_java() {
        let mut tag = zombie();
        tag.put_string("id", "Monster");
        assert!(!check_entity_tag(&tag).unwrap());
        tag.put_string("id", "Herobrine");
        assert!(!check_entity_tag(&tag).unwrap());
        let mut tag = zombie();
        tag.put_list("Pos", ListTag::Double(vec![1.0, 2.0]));
        assert!(check_entity_tag(&tag).is_err());
        let mut tag = zombie();
        tag.put_list("Rotation", ListTag::Double(vec![1.0, 2.0]));
        assert!(check_entity_tag(&tag).is_err());
        let mut tag = zombie();
        tag.put_int("Fire", 3);
        assert!(check_entity_tag(&tag).is_err());
        let mut tag = zombie();
        tag.remove("Motion");
        assert!(check_entity_tag(&tag).is_err());
    }
}
