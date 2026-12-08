//! The level's entities: an arena keyed by [`EntityId`], and `Level.entities`, the order they tick in.
//!
//! An entity acts while taken out of the arena ([`EntityArena::take`]), with the level borrowed mutably, and is put
//! back after ([`EntityArena::put_back`]). While it is out, lookups do not find it. See [`crate::entity`].
//!
//! Java code held entities by reference, and a reference kept a removed entity alive: a mob looking at a player who
//! has just died still turns to where the player fell, a dead player stays in `Level.players` until it respawns, and an
//! arrow whose skeleton has died still hurts on the skeleton's behalf. So an entity that leaves the level is buried
//! ([`EntityArena::bury`]): it stays findable by id, removed, as the object Java's references still reached. A grave is
//! kept for [`GRAVE_TICKS`] entity ticks, or while the level still lists the player in it.

use crate::entity::Entity;
use pc_core::EntityId;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::sync::Arc;
use std::sync::atomic::{AtomicI32, Ordering};

/// How many entity ticks a removed entity stays findable after it leaves the level: as long as an arrow lies in the
/// ground, the longest b1.7.3 keeps a reference to an entity that may be gone. A reference held longer than this finds
/// nothing, where Java's found the removed entity.
pub const GRAVE_TICKS: u64 = 1200;

/// Hashes an [`EntityId`] by one multiply (Fibonacci hashing), so the high bits the table probes with are mixed. Ids
/// are small counters chosen by the game, not by players, so they need no defence against collisions, and every
/// entity search looks up each entity it meets: SipHash cost more than the search's box tests.
#[derive(Default, Clone, Copy)]
pub struct IdHasher(u64);

impl Hasher for IdHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0.rotate_left(8) ^ b as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        }
    }

    fn write_i32(&mut self, n: i32) {
        self.0 = (n as u32 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
}

type IdMap<V> = HashMap<EntityId, V, BuildHasherDefault<IdHasher>>;

/// A removed entity, buried at an entity tick. `None` while it is taken out to act.
struct Grave {
    entity: Option<Box<dyn Entity>>,
    buried_at: u64,
}

/// See the module docs.
#[derive(Default)]
pub struct EntityArena {
    entities: IdMap<Box<dyn Entity>>,
    /// Entities that have left the level, still findable by id.
    graveyard: IdMap<Grave>,
    /// How many times the level has ticked its entities, to date the graves.
    ticks: u64,
    /// `Level.entities`: the ids in the order they were added, which is the order they tick in.
    pub order: Vec<EntityId>,
    /// `Entity.entityCounter`: the next entity id. Java's was one static for the whole game; a level has its own here
    /// so tests run apart, and levels that must share one (the integrated server's and the client's) share it with
    /// [`EntityArena::with_id_counter`].
    ids: Arc<AtomicI32>,
    /// `Level.allPlayersAreSleeping`, kept with the entities.
    pub all_players_sleeping: bool,
}

impl EntityArena {
    pub fn new() -> Self {
        Self::default()
    }

    /// An empty arena that takes its ids from a shared counter.
    pub fn with_id_counter(ids: Arc<AtomicI32>) -> Self {
        EntityArena { ids, ..Self::default() }
    }

    /// The id counter, to share with another level.
    pub fn id_counter(&self) -> Arc<AtomicI32> {
        self.ids.clone()
    }

    /// `entityCounter++`.
    pub fn next_id(&self) -> EntityId {
        EntityId(self.ids.fetch_add(1, Ordering::Relaxed))
    }

    /// Puts an entity in the arena without listing it in [`EntityArena::order`]. Returns the entity it replaced.
    pub fn insert(&mut self, entity: Box<dyn Entity>) -> Option<Box<dyn Entity>> {
        self.entities.insert(entity.id(), entity)
    }

    /// The entity with this id: in the level, or buried.
    pub fn get(&self, id: EntityId) -> Option<&dyn Entity> {
        match self.entities.get(&id) {
            Some(e) => Some(&**e),
            None => self.graveyard.get(&id).and_then(|g| g.entity.as_deref()),
        }
    }

    /// The entity with this id, in the level (not buried).
    pub fn get_mut(&mut self, id: EntityId) -> Option<&mut (dyn Entity + 'static)> {
        self.entities.get_mut(&id).map(|e| &mut **e)
    }

    /// Whether [`EntityArena::get`] finds it.
    pub fn contains(&self, id: EntityId) -> bool {
        self.get(id).is_some()
    }

    /// Takes an entity out to act, from the level or its grave. Put it back with [`EntityArena::put_back`].
    pub fn take(&mut self, id: EntityId) -> Option<Box<dyn Entity>> {
        match self.entities.remove(&id) {
            Some(e) => Some(e),
            None => self.graveyard.get_mut(&id).and_then(|g| g.entity.take()),
        }
    }

    /// Puts back what [`EntityArena::take`] took: in its grave, if it came from one.
    pub fn put_back(&mut self, entity: Box<dyn Entity>) {
        match self.graveyard.get_mut(&entity.id()) {
            Some(grave) if grave.entity.is_none() => grave.entity = Some(entity),
            _ => {
                self.entities.insert(entity.id(), entity);
            }
        }
    }

    /// Removes an entity from the arena (not from the order). Bury it after, if it is leaving the level.
    pub fn remove(&mut self, id: EntityId) -> Option<Box<dyn Entity>> {
        self.entities.remove(&id)
    }

    /// Keeps an entity that has left the level findable for a while. See the module docs.
    pub fn bury(&mut self, entity: Box<dyn Entity>) {
        self.graveyard.insert(entity.id(), Grave { entity: Some(entity), buried_at: self.ticks });
    }

    /// Takes a buried entity out of its grave for good, so it can join the level again: the client's level (WP13)
    /// adds back entities the server still has that left with their chunk, as b1.7.3's `MultiPlayerLevel` re-added
    /// the same objects.
    pub fn unbury(&mut self, id: EntityId) -> Option<Box<dyn Entity>> {
        self.graveyard.remove(&id).and_then(|g| g.entity)
    }

    /// Counts an entity tick, and empties the graves older than [`GRAVE_TICKS`] whose entity is not in `players`
    /// (`Level.players`, which keeps a dead player until it respawns) or taken out.
    pub fn tick_graveyard(&mut self, players: &[EntityId]) {
        self.ticks += 1;
        let now = self.ticks;
        if !self.graveyard.is_empty() {
            self.graveyard
                .retain(|id, g| g.entity.is_none() || now - g.buried_at < GRAVE_TICKS || players.contains(id));
        }
    }

    /// How many entities are in the level's arena (taken-out and buried ones not counted).
    pub fn len(&self) -> usize {
        self.entities.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entities.is_empty()
    }
}
