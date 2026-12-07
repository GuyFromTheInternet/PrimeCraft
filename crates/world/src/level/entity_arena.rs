//! The level's entities: an arena keyed by [`EntityId`], and `Level.entities`, the order they tick in.
//!
//! An entity acts while taken out of the arena ([`EntityArena::take`]), with the level borrowed mutably, and is put
//! back after ([`EntityArena::put_back`]). While it is out, lookups do not find it. See [`crate::entity`].

use crate::entity::Entity;
use pc_core::EntityId;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicI32, Ordering};

/// See the module docs.
#[derive(Default)]
pub struct EntityArena {
    entities: HashMap<EntityId, Box<dyn Entity>>,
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

    pub fn get(&self, id: EntityId) -> Option<&dyn Entity> {
        self.entities.get(&id).map(|e| &**e)
    }

    pub fn get_mut(&mut self, id: EntityId) -> Option<&mut (dyn Entity + 'static)> {
        self.entities.get_mut(&id).map(|e| &mut **e)
    }

    pub fn contains(&self, id: EntityId) -> bool {
        self.entities.contains_key(&id)
    }

    /// Takes an entity out to act. Put it back with [`EntityArena::put_back`].
    pub fn take(&mut self, id: EntityId) -> Option<Box<dyn Entity>> {
        self.entities.remove(&id)
    }

    pub fn put_back(&mut self, entity: Box<dyn Entity>) {
        self.entities.insert(entity.id(), entity);
    }

    /// Removes an entity from the arena (not from the order).
    pub fn remove(&mut self, id: EntityId) -> Option<Box<dyn Entity>> {
        self.entities.remove(&id)
    }

    /// How many entities are in the arena (taken-out ones not counted).
    pub fn len(&self) -> usize {
        self.entities.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entities.is_empty()
    }
}
