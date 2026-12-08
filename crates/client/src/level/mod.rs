//! `client.multiplayer.MultiPlayerLevel`: the client's copy of the server's level, filled from packets.
//!
//! It is a [`Level`] that does not run itself: no random ticks, no scheduled ticks, no weather of its own. The server
//! sends its chunks, its block changes and its entities, and the client level keeps them as b1.7.3's did:
//! - **Blocks the client changes itself** (placing, digging, a door it opens) are noted with what was there before
//!   ([`Level::no_update_log`]). If the server has not confirmed the place within 80 ticks (a block update in that
//!   place, or a chunk or region over it), the old block comes back.
//! - **Entities the server put** (`forced`) stay in the level: one that leaves it (its chunk dropped, or removed by
//!   its own tick) joins again at the next level tick, up to ten a tick, until the server removes it. b1.7.3 kept
//!   these in a `HashSet`, which gave them back in an order of identity hashes; here they come back in the order
//!   they left.
//! - **The clock** counts on by itself between the server's time packets.
//!
//! The client level tells the client what changed for the frame and the ear ([`LevelChange`]): its listener, the one
//! b1.7.3's `LevelRenderer` was, records the calls, and the client acts on them ([`ClientLevel::take_changes`]).

pub mod chunk_cache;

use pc_core::{EntityId, mth};
use pc_render::sky::SkyLevel;
use pc_world::block_entity::BlockEntity;
use pc_world::dimension::Dimension;
use pc_world::entity::{Entity, EntityKind};
use pc_world::level::{Level, LevelInfo, LevelListener, LevelSource, NoUpdateChange};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// What changed in the client level that the frame, the ear or the particles act on: the calls b1.7.3's level made
/// on its `LevelRenderer`, in order.
#[derive(Clone, Debug, PartialEq)]
pub enum LevelChange {
    /// `tileChanged`.
    TileChanged { x: i32, y: i32, z: i32 },
    /// `setTilesDirty`.
    TilesDirty { x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32 },
    /// A falling block came or went (`entityAdded` and `entityRemoved` of a `FallingTile`).
    FallingBlockMoved { x: f64, y: f64, z: f64 },
    /// `playSound`.
    Sound { name: String, x: f64, y: f64, z: f64, volume: f32, pitch: f32 },
    /// `addParticle`. WP18: the particle engine adds it.
    Particle { name: String, x: f64, y: f64, z: f64, xa: f64, ya: f64, za: f64 },
    /// `playStreamingMusic`: a record starts, or stops (`None`).
    StreamingMusic { name: Option<String>, x: i32, y: i32, z: i32 },
    /// `levelEvent`.
    Event { source: Option<EntityId>, kind: i32, x: i32, y: i32, z: i32, data: i32 },
}

/// What the client level's listener records.
#[derive(Default)]
struct Recorded {
    changes: Vec<LevelChange>,
    /// Entities that joined (true) or left (false) the level, for the re-entries.
    entities: Vec<(EntityId, bool)>,
}

/// The client level's listener: records the level's calls for [`ClientLevel`] and the client.
struct Recorder(Arc<Mutex<Recorded>>);

impl Recorder {
    fn push(&self, change: LevelChange) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).changes.push(change);
    }

    fn entity(&self, entity: &dyn Entity, added: bool) {
        let mut r = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if entity.kind() == EntityKind::FallingBlock {
            let b = entity.base();
            r.changes.push(LevelChange::FallingBlockMoved { x: b.x, y: b.y, z: b.z });
        }
        r.entities.push((entity.id(), added));
    }
}

impl LevelListener for Recorder {
    fn tile_changed(&mut self, x: i32, y: i32, z: i32) {
        self.push(LevelChange::TileChanged { x, y, z });
    }

    fn set_tiles_dirty(&mut self, x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32) {
        self.push(LevelChange::TilesDirty { x0, y0, z0, x1, y1, z1 });
    }

    fn play_sound(&mut self, name: &str, x: f64, y: f64, z: f64, volume: f32, pitch: f32) {
        self.push(LevelChange::Sound { name: name.to_owned(), x, y, z, volume, pitch });
    }

    fn add_particle(&mut self, name: &str, x: f64, y: f64, z: f64, xa: f64, ya: f64, za: f64) {
        self.push(LevelChange::Particle { name: name.to_owned(), x, y, z, xa, ya, za });
    }

    fn entity_added(&mut self, entity: &dyn Entity) {
        self.entity(entity, true);
    }

    fn entity_removed(&mut self, entity: &dyn Entity) {
        self.entity(entity, false);
    }

    fn play_streaming_music(&mut self, name: &str, x: i32, y: i32, z: i32) {
        let name = (!name.is_empty()).then(|| name.to_owned());
        self.push(LevelChange::StreamingMusic { name, x, y, z });
    }

    fn tile_entity_changed(&mut self, x: i32, y: i32, z: i32, entity: &dyn BlockEntity) {
        let _ = (x, y, z, entity);
    }

    fn level_event(&mut self, source: Option<EntityId>, type_: i32, x: i32, y: i32, z: i32, data: i32) {
        self.push(LevelChange::Event { source, kind: type_, x, y, z, data });
    }
}

/// A block the client changed itself, and what to put back if the server does not confirm it (`ResetInfo`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ResetInfo {
    x: i32,
    y: i32,
    z: i32,
    ticks: i32,
    tile: i32,
    data: i32,
}

impl From<NoUpdateChange> for ResetInfo {
    fn from(c: NoUpdateChange) -> Self {
        ResetInfo { x: c.x, y: c.y, z: c.z, ticks: 80, tile: c.tile, data: c.data }
    }
}

/// Each client level has its own, so the sky knows when the level was replaced.
static NEXT_IDENTITY: AtomicU64 = AtomicU64::new(1);

/// See the module docs.
pub struct ClientLevel {
    pub level: Level,
    /// `updatesToReset`, oldest first.
    updates_to_reset: Vec<ResetInfo>,
    /// `entitiesById`: the entities the server put, by their ids.
    entities_by_id: HashSet<EntityId>,
    /// `forced`: the entities that stay in the level until the server removes them.
    forced: HashSet<EntityId>,
    /// `reEntries`: forced entities that left the level and join again, in the order they left.
    re_entries: Vec<EntityId>,
    /// Each entity's place as the server last sent it (`xp`, `yp`, `zp` over 32): moves add to it.
    server_pos: HashMap<EntityId, [f64; 3]>,
    recorded: Arc<Mutex<Recorded>>,
    identity: u64,
}

impl ClientLevel {
    /// `new MultiPlayerLevel(connection, seed, dimension)`: an empty level of the dimension, online, its spawn at 8, 64,
    /// 8 until the server says. `None` for a dimension b1.7.3 did not have.
    pub fn new(seed: i64, dimension: i32) -> Option<Self> {
        let kind = Dimension::get_new(dimension, seed)?.kind;
        let mut level = Level::new(LevelInfo::new(seed, "MpServer"), kind);
        level.is_online = true;
        level.entities_everywhere = true;
        level.no_update_log = Some(Vec::new());
        level.set_spawn_pos(pc_core::pos::BlockPos::new(8, 64, 8));
        let recorded = Arc::new(Mutex::new(Recorded::default()));
        level.add_listener(Box::new(Recorder(recorded.clone())));
        Some(ClientLevel {
            level,
            updates_to_reset: Vec::new(),
            entities_by_id: HashSet::new(),
            forced: HashSet::new(),
            re_entries: Vec::new(),
            server_pos: HashMap::new(),
            recorded,
            identity: NEXT_IDENTITY.fetch_add(1, Ordering::Relaxed),
        })
    }

    /// What changed since the last call, for the client to act on, in order.
    pub fn take_changes(&mut self) -> Vec<LevelChange> {
        self.note_entities();
        std::mem::take(&mut self.recorded.lock().unwrap_or_else(|e| e.into_inner()).changes)
    }

    /// Acts on the entities that joined and left since the last look, as b1.7.3's `entityAdded` and `entityRemoved`
    /// did at once: one that joined is no longer waiting to; a forced one that left waits to join again.
    fn note_entities(&mut self) {
        let entities = std::mem::take(&mut self.recorded.lock().unwrap_or_else(|e| e.into_inner()).entities);
        for (id, added) in entities {
            if added {
                self.re_entries.retain(|&e| e != id);
            } else if self.forced.contains(&id) && !self.re_entries.contains(&id) {
                self.re_entries.push(id);
            }
        }
    }

    /// Moves the level's notes of changed blocks into `updatesToReset`.
    fn note_resets(&mut self) {
        if let Some(log) = &mut self.level.no_update_log {
            self.updates_to_reset.extend(log.drain(..).map(ResetInfo::from));
        }
    }

    // ---- The tick ----------------------------------------------------------------------------------------------------

    /// The first half of `tick`: the clock, the sky's darkness, and up to ten entities back into the level. The
    /// client then handles the connection's packets (b1.7.3 called `connection.tick()` here) and calls
    /// [`ClientLevel::tick_resets`].
    pub fn tick_before_packets(&mut self) {
        // Singleplayer's clock, with PrimeCraft's fast time; b1.7.3's multiplayer level counted one a tick.
        let speed = self.level.day_time_speed;
        let time = self.level.get_time() + speed as i64;
        self.level.set_time(time);
        self.level.skipped_ticks += speed as i64 - 1;
        let new_dark = sky_darken(&self.level, 1.0);
        if new_dark != self.level.sky_darken {
            // `skyColorChanged`: the world's light follows the sky in the shaders, so nothing needs building again.
            self.level.sky_darken = new_dark;
        }
        self.note_entities();
        for _ in 0..10 {
            let Some(&id) = self.re_entries.first() else { break };
            if self.level.entities.get_mut(id).is_none() {
                match self.level.entities.unbury(id) {
                    Some(e) => {
                        self.add_entity(e);
                    }
                    // Gone for good (its grave was emptied): nothing to bring back.
                    None => self.re_entries.retain(|&e| e != id),
                }
            }
        }
    }

    /// The second half of `tick`: a block the client changed that the server has not confirmed in 80 ticks goes back
    /// to what it was.
    pub fn tick_resets(&mut self) {
        self.note_resets();
        let mut i = 0;
        while i < self.updates_to_reset.len() {
            let r = &mut self.updates_to_reset[i];
            r.ticks -= 1;
            if r.ticks == 0 {
                let r = self.updates_to_reset.remove(i);
                self.unlogged(|level| level.set_tile_and_data_no_update(r.x, r.y, r.z, r.tile, r.data));
                self.level.send_tile_updated(r.x, r.y, r.z);
                self.note_resets();
            } else {
                i += 1;
            }
        }
    }

    /// Runs `f` with the level's notes of changed blocks off: b1.7.3's `super.setTileAndDataNoUpdate`.
    fn unlogged<R>(&mut self, f: impl FnOnce(&mut Level) -> R) -> R {
        let log = self.level.no_update_log.take();
        let r = f(&mut self.level);
        self.level.no_update_log = log;
        r
    }

    /// SinglePlayer's `tickWeather` kept the last tick's rain and thunder for drawing between ticks; the server's
    /// `Weather` packets set the new levels ([`ClientLevel::set_weather`]). b1.7.3's multiplayer level never ran it,
    /// and its rain started and stopped at once.
    pub fn tick_weather(&mut self) {
        let level = &mut self.level;
        if !level.dimension.has_ceiling {
            level.o_rain_level = level.rain_level;
            level.o_thunder_level = level.thunder_level;
        }
    }

    /// `handleSetTime`: the server's clock, with PrimeCraft's tick time, fast time and held time.
    pub fn set_time(&mut self, time: i64, tick_time: i64, day_time_speed: i32, fixed_day_time: Option<i64>) {
        self.level.set_time(time);
        self.level.skipped_ticks = time - tick_time;
        self.level.day_time_speed = day_time_speed;
        self.level.fixed_day_time = fixed_day_time.unwrap_or(-1);
    }

    /// The rain and thunder the server's level has this tick.
    pub fn set_weather(&mut self, rain_level: f32, thunder_level: f32) {
        self.level.rain_level = rain_level;
        self.level.thunder_level = thunder_level;
    }

    /// `ensureAdded(e)`: puts the entity back in the level's list if it has fallen out of it, without its chunk or the
    /// listeners hearing.
    pub fn ensure_added(&mut self, id: EntityId) {
        if !self.level.entities.order.contains(&id) {
            if self.level.entities.get_mut(id).is_none() {
                match self.level.entities.unbury(id) {
                    Some(e) => {
                        self.level.entities.insert(e);
                    }
                    None => return,
                }
            }
            self.level.entities.order.push(id);
        }
    }

    // ---- Blocks ------------------------------------------------------------------------------------------------------

    /// `clearResetRegion`: the server has spoken for these places; the client's own changes there stay.
    pub fn clear_reset_region(&mut self, x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32) {
        self.note_resets();
        self.updates_to_reset.retain(|r| !(r.x >= x0 && r.y >= y0 && r.z >= z0 && r.x <= x1 && r.y <= y1 && r.z <= z1));
    }

    /// `doSetTileAndData`: a block the server sent, then the listeners and the neighbours told.
    pub fn do_set_tile_and_data(&mut self, x: i32, y: i32, z: i32, tile: i32, data: i32) -> bool {
        self.clear_reset_region(x, y, z, x, y, z);
        if self.unlogged(|level| level.set_tile_and_data_no_update(x, y, z, tile, data)) {
            self.level.tile_updated(x, y, z, tile);
            true
        } else {
            false
        }
    }

    /// `setChunkVisible`: the server makes room for a chunk, or the client forgets one and redraws where it was.
    pub fn set_chunk_visible(&mut self, x: i32, z: i32, visible: bool) {
        if visible {
            chunk_cache::create(&mut self.level, x, z);
        } else {
            chunk_cache::drop(&mut self.level, x, z);
            self.level.set_tiles_dirty(x * 16, 0, z * 16, x * 16 + 15, 128, z * 16 + 15);
        }
    }

    // ---- Entities ----------------------------------------------------------------------------------------------------

    /// `addEntity`: into the level and its chunk, and forced. An entity of the same id still in the level (removed,
    /// and waiting for the next entity tick to leave) leaves at once: the level keeps one entity per id.
    pub fn add_entity(&mut self, e: Box<dyn Entity>) -> bool {
        let id = e.id();
        if self.level.entities.get_mut(id).is_some() {
            self.purge(id);
        }
        let ok = self.level.add_entity(e);
        self.forced.insert(id);
        self.note_entities();
        if !ok && !self.re_entries.contains(&id) {
            self.re_entries.push(id);
        }
        ok
    }

    /// Takes an entity out of the level, its chunk and the player list at once, as the next entity tick would have.
    fn purge(&mut self, id: EntityId) {
        let Some(e) = self.level.entities.remove(id) else { return };
        let b = e.base();
        if b.in_chunk {
            if let Some(chunk) = self.level.get_chunk_mut(b.x_chunk, b.z_chunk) {
                chunk.remove_entity(id, b.y_chunk);
            }
        }
        self.level.entities.order.retain(|&o| o != id);
        self.level.players.retain(|&p| p != id);
        if e.kind() == EntityKind::FallingBlock {
            let r = Recorder(self.recorded.clone());
            r.push(LevelChange::FallingBlockMoved { x: b.x, y: b.y, z: b.z });
        }
    }

    /// `removeEntity(e)`: it is removed and leaves at the next entity tick; it is no longer forced.
    pub fn remove_entity(&mut self, id: EntityId) {
        self.level.remove_entity(id);
        self.forced.remove(&id);
    }

    /// `putEntity(id, e)`: an entity the server sent, under its id, in place of any it had under that id.
    pub fn put_entity(&mut self, mut e: Box<dyn Entity>, id: EntityId) {
        if self.entities_by_id.contains(&id) {
            self.remove_entity(id);
        }
        // The arena keeps one entity per id: an old one waiting to join again under this id does not.
        self.re_entries.retain(|&r| r != id);
        let _ = self.level.entities.unbury(id);
        self.forced.insert(id);
        e.base_mut().id = id;
        let pos = [e.base().x, e.base().y, e.base().z];
        self.server_pos.entry(id).or_insert(pos);
        self.add_entity(e);
        self.entities_by_id.insert(id);
    }

    /// `getEntity(id)`: an entity the server put, in the level or waiting to join it again.
    pub fn get_entity(&self, id: EntityId) -> Option<&dyn Entity> {
        if self.entities_by_id.contains(&id) { self.level.entities.get(id) } else { None }
    }

    /// Whether the server put an entity under this id that the client still has.
    pub fn has_entity(&self, id: EntityId) -> bool {
        self.entities_by_id.contains(&id)
    }

    /// `removeEntity(id)`: the server removed it. Returns whether the client had it.
    pub fn remove_entity_by_id(&mut self, id: EntityId) -> bool {
        if self.entities_by_id.remove(&id) {
            self.server_pos.remove(&id);
            self.forced.remove(&id);
            self.remove_entity(id);
            true
        } else {
            false
        }
    }

    /// The entity's place as the server last sent it (b1.7.3's `xp`, `yp`, `zp` over 32).
    pub fn server_pos(&self, id: EntityId) -> Option<[f64; 3]> {
        self.server_pos.get(&id).copied()
    }

    pub fn set_server_pos(&mut self, id: EntityId, pos: [f64; 3]) {
        self.server_pos.insert(id, pos);
    }

    /// How many forced entities wait to join the level again.
    pub fn re_entry_count(&self) -> usize {
        self.re_entries.len()
    }

    /// How many placed blocks wait for the server.
    pub fn reset_count(&mut self) -> usize {
        self.note_resets();
        self.updates_to_reset.len()
    }
}

/// `getSkyDarken(a)`: how many light levels the sky takes away at this time and weather, 0 to 11.
pub fn sky_darken(level: &Level, a: f32) -> i32 {
    let td = time_of_day(level, a);
    let mut br = 1.0 - (mth::cos(td * std::f32::consts::PI * 2.0) * 2.0 + 0.5);
    br = br.clamp(0.0, 1.0);
    br = 1.0 - br;
    br = (br as f64 * (1.0 - (level.get_rain_level(a) * 5.0) as f64 / 16.0)) as f32;
    br = (br as f64 * (1.0 - (level.get_thunder_level(a) * 5.0) as f64 / 16.0)) as f32;
    br = 1.0 - br;
    (br * 11.0) as i32
}

/// `getTimeOfDay(a)`, with PrimeCraft's held and fast time.
pub fn time_of_day(level: &Level, a: f32) -> f32 {
    if level.fixed_day_time >= 0 {
        level.dimension.get_time_of_day(level.fixed_day_time, 0.0)
    } else {
        level.dimension.get_time_of_day(level.get_time(), a * level.day_time_speed as f32)
    }
}

impl SkyLevel for ClientLevel {
    fn identity(&self) -> u64 {
        self.identity
    }

    fn get_seed(&self) -> i64 {
        self.level.get_seed()
    }

    fn get_time(&self) -> i64 {
        self.level.get_time()
    }

    fn get_tick_time(&self) -> i64 {
        self.level.get_tick_time()
    }

    fn fixed_day_time(&self) -> i64 {
        self.level.fixed_day_time
    }

    fn day_time_speed(&self) -> i32 {
        self.level.day_time_speed
    }

    fn lightning_flash(&self) -> i32 {
        self.level.lightning_flash
    }

    fn get_rain_level(&self, a: f32) -> f32 {
        self.level.get_rain_level(a)
    }

    fn get_thunder_level(&self, a: f32) -> f32 {
        self.level.get_thunder_level(a)
    }

    fn dimension(&self) -> &Dimension {
        &self.level.dimension
    }

    fn get_light_color(&self, x: i32, y: i32, z: i32, min_block: i32) -> i32 {
        LevelSource::get_light_color(&self.level, x, y, z, min_block)
    }
}
