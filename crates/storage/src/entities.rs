//! Entities in saves: what `OldChunkStorage` does with a chunk's entity tags. Loading makes each entity with
//! `EntityIO.loadStatic` ([`entity_io::load_static`]), and saving writes it with `Entity.save` ([`save_entity`]).
//!
//! The IO thread checks each tag first ([`check_entity_tag`]) for the reads that make `Entity.load` throw, so a chunk
//! that b1.7.3 failed to load fails here too. The subclasses' `readAdditionalSaveData` also threw on a field of the
//! wrong type; here such a field reads as its default, as a missing one did in Java.

use pc_nbt::{CompoundTag, NbtError};
use pc_world::entity::{Entity, entity_io};

/// What `EntityIO.loadStatic` does with a tag: `Ok(true)` if it makes an entity, `Ok(false)` if it skips the tag
/// ("Skipping Entity with id ..."), and an error where `Entity.load` throws, which fails the whole chunk.
pub fn check_entity_tag(tag: &CompoundTag) -> Result<bool, NbtError> {
    let id = tag.try_get_string("id")?;
    if !entity_io::get_kind_by_id(id).is_some_and(entity_io::can_make) {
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

/// `Entity.save(tag)`: the entity's tag, or `None` where Java returned false (it is removed, or has no save id, as a
/// player has none).
pub fn save_entity(entity: &dyn Entity) -> Option<CompoundTag> {
    let mut tag = CompoundTag::new();
    entity.save(&mut tag).then_some(tag)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pc_nbt::ListTag;
    use pc_world::dimension::DimensionKind;
    use pc_world::level::{Level, LevelInfo};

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
    fn loads_a_tag_and_saves_it_as_the_class_does() {
        let level = Level::new(LevelInfo::new(1, "entities"), DimensionKind::Normal);
        let tag = zombie();
        assert!(check_entity_tag(&tag).unwrap());
        let mut e = entity_io::load_static(&tag, &level).unwrap();
        assert_eq!((e.base().x, e.base().y, e.base().z), (1.5, 64.0, -2.5));
        assert_eq!(e.base().y_rot, 90.0);
        // A mob's tag without "Health" loads with 10, as Mob.readAdditionalSaveData did. Its other fields come in as
        // their defaults, and a second load and save changes nothing.
        let saved = save_entity(&*e).unwrap();
        assert_eq!(saved.get_short("Health"), 10);
        let again = save_entity(&*entity_io::load_static(&saved, &level).unwrap()).unwrap();
        assert_eq!(pc_nbt::write("", &again).unwrap(), pc_nbt::write("", &saved).unwrap());
        e.base_mut().removed = true;
        assert!(save_entity(&*e).is_none());
    }

    #[test]
    fn skips_and_fails_as_java() {
        // "Mob" is registered, but Java's Mob is abstract: making one throws, and the tag is skipped. "Monster" is not.
        let mut tag = zombie();
        tag.put_string("id", "Mob");
        assert!(!check_entity_tag(&tag).unwrap());
        tag.put_string("id", "Monster");
        assert!(check_entity_tag(&tag).unwrap());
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
