//! `world.entity.EntityIO`: the entity types that are saved, with their save ids ("Pig") and numeric ids (90), and
//! making an entity from either.

use crate::entity::animal::{Chicken, Cow, Pig, Sheep, Squid, Wolf};
use crate::entity::item::{Boat, FallingBlock, ItemEntity, Minecart, PrimedTnt};
use crate::entity::monster::{Creeper, Ghast, Giant, PigZombie, PlainMonster, Skeleton, Slime, Spider, Zombie};
use crate::entity::painting::Painting;
use crate::entity::projectile::{Arrow, Snowball};
use crate::entity::{Entity, EntityKind};
use crate::level::Level;
use pc_nbt::CompoundTag;

/// The registered types, in the order Java's static block registered them: kind, save id, numeric id.
pub const TYPES: [(EntityKind, &str, i32); 24] = [
    (EntityKind::Arrow, "Arrow", 10),
    (EntityKind::Snowball, "Snowball", 11),
    (EntityKind::Item, "Item", 1),
    (EntityKind::Painting, "Painting", 9),
    (EntityKind::Mob, "Mob", 48),
    (EntityKind::Monster, "Monster", 49),
    (EntityKind::Creeper, "Creeper", 50),
    (EntityKind::Skeleton, "Skeleton", 51),
    (EntityKind::Spider, "Spider", 52),
    (EntityKind::Giant, "Giant", 53),
    (EntityKind::Zombie, "Zombie", 54),
    (EntityKind::Slime, "Slime", 55),
    (EntityKind::Ghast, "Ghast", 56),
    (EntityKind::PigZombie, "PigZombie", 57),
    (EntityKind::Pig, "Pig", 90),
    (EntityKind::Sheep, "Sheep", 91),
    (EntityKind::Cow, "Cow", 92),
    (EntityKind::Chicken, "Chicken", 93),
    (EntityKind::Squid, "Squid", 94),
    (EntityKind::Wolf, "Wolf", 95),
    (EntityKind::PrimedTnt, "PrimedTnt", 20),
    (EntityKind::FallingBlock, "FallingSand", 21),
    (EntityKind::Minecart, "Minecart", 40),
    (EntityKind::Boat, "Boat", 41),
];

/// `newInstance(level)` for a registered kind: the entity its `(Level)` constructor makes. None for `Mob`, which
/// cannot be made ([`can_make`]).
pub fn new_of_kind(kind: EntityKind, level: &Level) -> Option<Box<dyn Entity>> {
    Some(match kind {
        EntityKind::Arrow => Box::new(Arrow::new(level)),
        EntityKind::Snowball => Box::new(Snowball::new(level)),
        EntityKind::Item => Box::new(ItemEntity::empty(level)),
        EntityKind::Painting => Box::new(Painting::empty(level)),
        EntityKind::Monster => Box::new(PlainMonster::new(level)),
        EntityKind::Creeper => Box::new(Creeper::new(level)),
        EntityKind::Skeleton => Box::new(Skeleton::new(level)),
        EntityKind::Spider => Box::new(Spider::new(level)),
        EntityKind::Giant => Box::new(Giant::new(level)),
        EntityKind::Zombie => Box::new(Zombie::new(level)),
        EntityKind::Slime => Box::new(Slime::new(level)),
        EntityKind::Ghast => Box::new(Ghast::new(level)),
        EntityKind::PigZombie => Box::new(PigZombie::new(level)),
        EntityKind::Pig => Box::new(Pig::new(level)),
        EntityKind::Sheep => Box::new(Sheep::new(level)),
        EntityKind::Cow => Box::new(Cow::new(level)),
        EntityKind::Chicken => Box::new(Chicken::new(level)),
        EntityKind::Squid => Box::new(Squid::new(level)),
        EntityKind::Wolf => Box::new(Wolf::new(level)),
        EntityKind::PrimedTnt => Box::new(PrimedTnt::empty(level)),
        EntityKind::FallingBlock => Box::new(FallingBlock::empty(level)),
        EntityKind::Minecart => Box::new(Minecart::empty(level)),
        EntityKind::Boat => Box::new(Boat::empty(level)),
        _ => return None,
    })
}

/// Whether `newInstance` makes an entity of a registered kind. Java's `Mob` is abstract, so making one throws, and
/// `loadStatic` and `newById` skip its id ("Mob", 48) as an unknown one. `Monster` (49) is made.
pub fn can_make(kind: EntityKind) -> bool {
    kind != EntityKind::Mob
}

/// The kind with this save id.
pub fn get_kind_by_id(id: &str) -> Option<EntityKind> {
    TYPES.iter().find(|t| t.1 == id).map(|t| t.0)
}

/// `newEntity(id, level)`: a new entity of the type with this save id.
pub fn new_entity(id: &str, level: &Level) -> Option<Box<dyn Entity>> {
    new_of_kind(get_kind_by_id(id)?, level)
}

/// `loadStatic(tag, level)`: the entity a save tag describes, loaded; none for an unknown id.
pub fn load_static(tag: &CompoundTag, level: &Level) -> Option<Box<dyn Entity>> {
    let id = tag.get_string("id");
    match new_entity(id, level) {
        Some(mut e) => {
            e.load(tag);
            Some(e)
        }
        None => {
            tracing::info!("Skipping Entity with id {id}");
            None
        }
    }
}

/// `newById(id, level)`: a new entity of the type with this numeric id.
pub fn new_by_id(id: i32, level: &Level) -> Option<Box<dyn Entity>> {
    let e = TYPES.iter().find(|t| t.2 == id).and_then(|t| new_of_kind(t.0, level));
    if e.is_none() {
        tracing::info!("Skipping Entity with id {id}");
    }
    e
}

/// `getIds()`: every save id.
pub fn get_ids() -> impl Iterator<Item = &'static str> {
    TYPES.iter().map(|t| t.1)
}

/// `getId(e)`: the numeric id of a registered kind.
pub fn get_id(kind: EntityKind) -> Option<i32> {
    TYPES.iter().find(|t| t.0 == kind).map(|t| t.2)
}

/// `getEncodeId(e)`: the save id of a registered kind; none for the rest, which are not saved.
pub fn get_encode_id(kind: EntityKind) -> Option<&'static str> {
    TYPES.iter().find(|t| t.0 == kind).map(|t| t.1)
}
