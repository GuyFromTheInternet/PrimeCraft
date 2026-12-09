//! `world.level.Level`: the shared core of a level. Blocks and data with b1.7.3's update rules, the chunk edits that
//! called back into the level, heightmaps and the light reads, collision boxes and ray picking, block entities, the
//! entity arena and its tick, scheduled ticks, signals, time and weather, and the listeners.
//!
//! What only a server level does (the whole-level tick, mob spawning, random ticks, saving, the sky's darkness from
//! the time of day) is WP11's and WP03's, and the light engine is WP08's; each such place in here says so.

use super::block_runtime::BlockRuntime;
use super::entity_arena::EntityArena;
use super::level_info::LevelInfo;
use super::level_listener::LevelListener;
use super::level_source::LevelSource;
use super::scheduled_ticks::ScheduledTicks;
use crate::biome::BiomeSource;
use crate::block::blocks;
use crate::block_entity::BlockEntity;
use crate::chunk::empty_level_chunk;
use crate::chunk::{ChunkMap, LevelChunk};
use crate::dimension::{Dimension, DimensionKind, SpawnLevel};
use crate::entity::Entity;
use crate::item::ItemStack;
use crate::light::{LightEngine, LightLayer, LightMode, LightUpdate, b173, light_color};
use crate::material::Material;
use crate::saved_data::{MemorySavedData, SavedData, SavedDataFactory, SavedDataStore};
use pc_core::pos::BlockPos;
use pc_core::{Aabb, EntityId, HitResult, JavaRandom, Vec3, mth, randoms};
use std::collections::HashMap;

/// The world's edge: blocks at x or z beyond ±32000000 read as air. b1.7.3 let z reach 32000000 itself, one more than
/// x; that slip is kept.
#[inline]
const fn in_world(x: i32, z: i32) -> bool {
    x >= -32000000 && z >= -32000000 && x < 32000000 && z <= 32000000
}

/// What hears light update requests: the layer and the box `[x0, y0, z0, x1, y1, z1]`.
pub type LightRequestHook = Box<dyn FnMut(LightLayer, [i32; 6]) + Send>;

/// A server's answer to [`Level::may_interact`]: the level, the player, and the block it would change.
pub type InteractRule = std::sync::Arc<dyn Fn(&Level, &dyn Entity, i32, i32, i32) -> bool + Send + Sync>;

/// See the module docs.
pub struct Level {
    /// `Level.random`: what blocks and entities draw from while ticking.
    pub random: JavaRandom,
    /// The level is a client's copy of the server's (`isOnline`): blocks do not react or drop.
    pub is_online: bool,
    /// While set, neighbours are not told of changes.
    pub no_neighbor_update: bool,
    /// Scheduled ticks run at once (used while generating).
    pub insta_tick: bool,
    pub is_new: bool,
    pub is_finding_spawn: bool,
    /// How many light levels the sky takes away at this time and weather, 0-11. WP03 and WP11 work it out.
    pub sky_darken: i32,
    pub difficulty: i32,
    /// `randValue`: the random-tick picker's state (WP11).
    pub rand_value: i32,
    pub o_rain_level: f32,
    pub rain_level: f32,
    pub o_thunder_level: f32,
    pub thunder_level: f32,
    pub lightning_time: i32,
    pub lightning_flash: i32,
    /// PrimeCraft: when 0 or more, the sun and sky stay at this time while the clock runs on.
    pub fixed_day_time: i64,
    /// PrimeCraft: how many ticks the clock moves each tick (fast time).
    pub day_time_speed: i32,
    /// How far fast time has put the clock beyond the ticks that went by.
    pub skipped_ticks: i64,
    pub ticks_since_save: i32,
    pub save_interval: i32,
    pub delay_until_next_mood_sound: i32,
    pub spawn_enemies: bool,
    pub spawn_friendlies: bool,
    pub all_players_are_sleeping: bool,
    /// The dimension, with its biome source, made for this level's seed.
    pub dimension: Dimension,
    pub info: LevelInfo,
    /// What blocks kept in fields and statics in Java.
    pub block_runtime: BlockRuntime,
    /// `Item.random`: what items draw from (the bow's pitch, bone meal on grass). A static in Java, shared by every
    /// level of the process; here each level has its own, as with [`BlockRuntime`].
    pub item_random: JavaRandom,
    /// `savedDataStorage`: the maps. One that holds them in memory until the server gives the level its own.
    pub saved_data: Box<dyn SavedDataStore>,
    pub entities: EntityArena,
    /// `entitiesToRemove`: entities of unloaded chunks, dropped at the next entity tick.
    pub entities_to_remove: Vec<EntityId>,
    /// `levelEntities`: entities outside the arena and the chunks (lightning bolts).
    pub level_entities: Vec<Box<dyn Entity>>,
    /// `players`, in the order they joined.
    pub players: Vec<EntityId>,
    /// `tileEntityList`: the block entities that tick, in order, by place and serial (see [`Level::tick_entities`]).
    pub tile_entity_list: Vec<(BlockPos, u64)>,
    /// Block entities that left their chunk while still listed: Java kept ticking such objects.
    orphan_block_entities: HashMap<u64, Box<dyn BlockEntity>>,
    pending_tile_entities: Vec<Box<dyn BlockEntity>>,
    updating_tile_entities: bool,
    /// The block entity being ticked, out of its chunk: its place and serial, and whether it was removed meanwhile.
    ticking_block_entity: Option<(BlockPos, u64, bool)>,
    /// The block entity being ticked set itself at its place again ([`Level::set_ticking_tile_entity_again`]).
    requeue_ticking_block_entity: bool,
    next_block_entity_serial: u64,
    pub scheduled_ticks: ScheduledTicks,
    listeners: Vec<Box<dyn LevelListener>>,
    chunks: ChunkMap<Box<LevelChunk>>,
    /// Hears every light update request before the light engine does, with its layer and box: for tests and tools
    /// that check the requests against Java's.
    pub light_request_hook: Option<LightRequestHook>,
    /// Grows saplings into trees with pc-worldgen's features: the server installs it (WP09). Without it no sapling
    /// grows.
    pub tree_grower: Option<crate::block::sapling::TreeGrower>,
    /// The light engine (WP08): the queued boxes and what it needs to settle them. In exact runs it holds only the queue,
    /// for b1.7.3's drain (WP24, [`LightMode::B173`]).
    light: LightEngine,
    /// While set, [`Level::set_tile_no_update`], [`Level::set_data_no_update`] and
    /// [`Level::set_tile_and_data_no_update`] note what each place held before a change they made. The client's level
    /// (WP13) takes these notes to put a block back if the server does not confirm it: b1.7.3's `MultiPlayerLevel`
    /// overrode the three methods to keep its `updatesToReset`.
    pub no_update_log: Option<Vec<NoUpdateChange>>,
    /// Entities are added, ticked and placed as though every chunk were loaded. b1.7.3's client asked its
    /// `MultiPlayerChunkCache`, whose `hasChunk` answered true for every chunk: an entity the server sent beyond the
    /// client's chunks still joined the level and moved, filed under an empty chunk that kept nothing. Only the
    /// entity bookkeeping sees this; blocks, light and drawing still see the chunks there are. Set by the client's
    /// level (WP13).
    pub entities_everywhere: bool,
    /// What [`Level::explode`] passes to `Explosion.addParticles`: true as b1.7.3's `Level` (singleplayer, and so the
    /// integrated server), false on a dedicated server's level, as `ServerLevel.explode` passed (WP11 sets it). It
    /// decides whether the explosion draws its smoke's numbers from the level's random.
    pub explosion_particles: bool,
    /// The server's level (`ServerLevel.tick(e, actual)`): an entity a player rides ticks when that player's move
    /// comes in, not in the level's pass; and with `spawn_friendlies` off, animals go as they tick.
    pub server_tick_rules: bool,
    /// What [`Level::may_interact`] asks, when set: a dedicated server's spawn protection (WP11). Unset, any player
    /// may change any block, as on b1.7.3's own `Level`.
    pub interact_rule: Option<InteractRule>,
}

/// A place [`Level::no_update_log`] noted: what it held before a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoUpdateChange {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub tile: i32,
    pub data: i32,
}

impl Level {
    /// A level with no chunks, from its save data and the kind of dimension it is in. The dimension is made for the
    /// seed in `info`, as Java's `dimension.init(level)` made its biome source from the level's seed. Java's field
    /// initialisers drew one number from the level random (`delayUntilNextMoodSound`); so does this. WP11 then picks
    /// the spawn on a new level (`setInitialSpawn`, through [`SpawnLevel`]) and works out the sky's darkness
    /// (`updateSkyBrightness`).
    pub fn new(info: LevelInfo, dimension: DimensionKind) -> Self {
        let rand_value = randoms::next_int(0x52414E4456414C);
        let mut random = randoms::create(0x4C4556454C);
        let delay_until_next_mood_sound = random.next_int_bounded(12000);
        let dimension = Dimension::new(dimension, info.seed);
        let mut level = Level {
            random,
            is_online: false,
            no_neighbor_update: false,
            insta_tick: false,
            is_new: false,
            is_finding_spawn: false,
            sky_darken: 0,
            difficulty: 0,
            rand_value,
            o_rain_level: 0.0,
            rain_level: 0.0,
            o_thunder_level: 0.0,
            thunder_level: 0.0,
            lightning_time: 0,
            lightning_flash: 0,
            fixed_day_time: -1,
            day_time_speed: 1,
            skipped_ticks: 0,
            ticks_since_save: 0,
            save_interval: 40,
            delay_until_next_mood_sound,
            spawn_enemies: true,
            spawn_friendlies: true,
            all_players_are_sleeping: false,
            dimension,
            info,
            block_runtime: BlockRuntime::new(),
            item_random: randoms::create(0x4954454D),
            saved_data: Box::new(MemorySavedData::default()),
            entities: EntityArena::new(),
            entities_to_remove: Vec::new(),
            level_entities: Vec::new(),
            players: Vec::new(),
            tile_entity_list: Vec::new(),
            orphan_block_entities: HashMap::new(),
            pending_tile_entities: Vec::new(),
            updating_tile_entities: false,
            ticking_block_entity: None,
            requeue_ticking_block_entity: false,
            next_block_entity_serial: 1,
            scheduled_ticks: ScheduledTicks::new(),
            listeners: Vec::new(),
            chunks: ChunkMap::new(),
            light_request_hook: None,
            tree_grower: None,
            light: LightEngine::with_mode(LightMode::for_this_run()),
            no_update_log: None,
            entities_everywhere: false,
            explosion_particles: true,
            server_tick_rules: false,
            interact_rule: None,
        };
        level.init_weather();
        level
    }

    /// `initWeather`.
    fn init_weather(&mut self) {
        if self.info.raining {
            self.rain_level = 1.0;
            if self.info.thundering {
                self.thunder_level = 1.0;
            }
        }
    }

    // ---- Chunks -------------------------------------------------------------------------------------------------------

    /// The loaded chunks.
    pub fn chunks(&self) -> &ChunkMap<Box<LevelChunk>> {
        &self.chunks
    }

    /// Puts a chunk into the level (the chunk cache's job, WP11) and returns the one it replaced. At the next
    /// [`Level::update_lights`] the light engine lights it if it is [`LightState::Unlit`](crate::light::LightState)
    /// and joins its light to its neighbours'; in exact runs ([`LightMode::B173`]) it keeps the light it came with.
    pub fn insert_chunk(&mut self, chunk: Box<LevelChunk>) -> Option<Box<LevelChunk>> {
        self.light.chunk_inserted(&chunk);
        self.chunks.insert(chunk.x, chunk.z, chunk)
    }

    /// Takes a chunk out of the level.
    pub fn remove_chunk(&mut self, x: i32, z: i32) -> Option<Box<LevelChunk>> {
        self.chunks.remove(x, z)
    }

    /// `hasChunk`: whether the chunk at chunk position `(x, z)` is loaded.
    #[inline]
    pub fn has_chunk(&self, x: i32, z: i32) -> bool {
        self.chunks.contains(x, z)
    }

    /// `getChunk(x, z)`, by chunk position. `None` where Java handed out its empty chunk.
    #[inline]
    pub fn get_chunk(&self, x: i32, z: i32) -> Option<&LevelChunk> {
        self.chunks.get(x, z).map(|c| &**c)
    }

    #[inline]
    pub fn get_chunk_mut(&mut self, x: i32, z: i32) -> Option<&mut LevelChunk> {
        self.chunks.get_mut(x, z).map(|c| &mut **c)
    }

    /// `getChunkAt(x, z)`, by block position.
    pub fn get_chunk_at(&self, x: i32, z: i32) -> Option<&LevelChunk> {
        self.get_chunk(x >> 4, z >> 4)
    }

    pub fn has_chunk_at(&self, x: i32, y: i32, z: i32) -> bool {
        (0..128).contains(&y) && self.has_chunk(x >> 4, z >> 4)
    }

    /// `hasChunksAt(x, y, z, r)`.
    pub fn has_chunks_at_r(&self, x: i32, y: i32, z: i32, r: i32) -> bool {
        self.has_chunks_at(x - r, y - r, z - r, x + r, y + r, z + r)
    }

    /// `hasChunksAt(x0, y0, z0, x1, y1, z1)`: whether every chunk the box touches is loaded.
    pub fn has_chunks_at(&self, x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32) -> bool {
        if y1 >= 0 && y0 < 128 {
            let (x0, z0, x1, z1) = (x0 >> 4, z0 >> 4, x1 >> 4, z1 >> 4);
            if x1 - x0 == 4 && z1 - z0 == 4 {
                return self.has_chunks_around(x0 + 2, z0 + 2);
            }
            for x in x0..=x1 {
                for z in z0..=z1 {
                    if !self.has_chunk(x, z) {
                        return false;
                    }
                }
            }
            true
        } else {
            false
        }
    }

    /// Whether the 5 × 5 chunks round chunk `(x, z)` are all loaded. (The chunk cache can answer this from
    /// [`LevelChunk::loaded_around`]; WP11.)
    pub fn has_chunks_around(&self, x: i32, z: i32) -> bool {
        for i in x - 2..=x + 2 {
            for j in z - 2..=z + 2 {
                if !self.has_chunk(i, j) {
                    return false;
                }
            }
        }
        true
    }

    // ---- Blocks -------------------------------------------------------------------------------------------------------

    /// The block at `(x, y, z)`: 0 outside the world or where no chunk is loaded.
    #[inline]
    pub fn get_tile(&self, x: i32, y: i32, z: i32) -> i32 {
        if !in_world(x, z) || !(0..128).contains(&y) {
            return 0;
        }
        match self.chunks.get(x >> 4, z >> 4) {
            Some(c) => c.get_tile(x & 15, y, z & 15),
            None => 0,
        }
    }

    pub fn is_empty_tile(&self, x: i32, y: i32, z: i32) -> bool {
        self.get_tile(x, y, z) == 0
    }

    #[inline]
    pub fn get_data(&self, x: i32, y: i32, z: i32) -> i32 {
        if !in_world(x, z) || !(0..128).contains(&y) {
            return 0;
        }
        match self.chunks.get(x >> 4, z >> 4) {
            Some(c) => c.get_data(x & 15, y, z & 15),
            None => 0,
        }
    }

    pub fn get_material(&self, x: i32, y: i32, z: i32) -> &'static Material {
        LevelSource::get_material(self, x, y, z)
    }

    /// `getBiomeSource()`: the dimension's biomes.
    pub fn get_biome_source(&self) -> &BiomeSource {
        &self.dimension.biome_source
    }

    /// `getTopTile`: the block under the first air above y 63.
    pub fn get_top_tile(&self, x: i32, z: i32) -> i32 {
        let mut y = 63;
        while !self.is_empty_tile(x, y + 1, z) {
            y += 1;
        }
        self.get_tile(x, y, z)
    }

    /// `getTopSolidBlock`: one above the highest block that blocks motion or is liquid, or -1.
    pub fn get_top_solid_block(&self, x: i32, z: i32) -> i32 {
        let Some(chunk) = self.get_chunk_at(x, z) else { return -1 };
        let (x, z) = (x & 15, z & 15);
        let mut y = 127;
        while y > 0 {
            let t = chunk.get_tile(x, y, z);
            let material = if t == 0 { &crate::material::AIR } else { blocks().material[t as usize] };
            if material.blocks_motion() || material.is_liquid() {
                return y + 1;
            }
            y -= 1;
        }
        -1
    }

    /// `setTileAndDataRaw` (PrimeCraft's harness): sets a block and data with no reaction from either block, and no
    /// notice to anything.
    pub fn set_tile_and_data_raw(&mut self, x: i32, y: i32, z: i32, tile: i32, data: i32) -> bool {
        if !in_world(x, z) || !(0..128).contains(&y) {
            return false;
        }
        self.chunk_set_tile_and_data(x >> 4, z >> 4, x & 15, y, z & 15, tile, data, false)
    }

    /// `setTileAndDataNoUpdate`: sets a block and data, with the blocks reacting, but without telling the listeners
    /// or the neighbours.
    pub fn set_tile_and_data_no_update(&mut self, x: i32, y: i32, z: i32, tile: i32, data: i32) -> bool {
        if !in_world(x, z) || !(0..128).contains(&y) {
            return false;
        }
        let old = self.before_no_update(x, y, z);
        let changed = self.chunk_set_tile_and_data(x >> 4, z >> 4, x & 15, y, z & 15, tile, data, true);
        self.after_no_update(old, changed)
    }

    /// What [`Level::no_update_log`] needs before a change: the place and what it holds.
    fn before_no_update(&self, x: i32, y: i32, z: i32) -> Option<NoUpdateChange> {
        self.no_update_log.is_some().then(|| NoUpdateChange {
            x,
            y,
            z,
            tile: self.get_tile(x, y, z),
            data: self.get_data(x, y, z),
        })
    }

    /// Notes `old` in [`Level::no_update_log`] if the change was made, and passes `changed` on.
    fn after_no_update(&mut self, old: Option<NoUpdateChange>, changed: bool) -> bool {
        if changed && let (Some(log), Some(old)) = (&mut self.no_update_log, old) {
            log.push(old);
        }
        changed
    }

    /// `setTileNoUpdate`: as [`Level::set_tile_and_data_no_update`] with data 0, by `LevelChunk.setTile`'s rules.
    pub fn set_tile_no_update(&mut self, x: i32, y: i32, z: i32, tile: i32) -> bool {
        if !in_world(x, z) || !(0..128).contains(&y) {
            return false;
        }
        let old = self.before_no_update(x, y, z);
        let changed = self.chunk_set_tile(x >> 4, z >> 4, x & 15, y, z & 15, tile);
        self.after_no_update(old, changed)
    }

    /// `setData`: sets the data, then tells the listeners (blocks that send their data) or the neighbours.
    pub fn set_data(&mut self, x: i32, y: i32, z: i32, data: i32) {
        if self.set_data_no_update(x, y, z, data) {
            let tile = self.get_tile(x, y, z);
            if blocks().send_tile_data[(tile & 0xFF) as usize] {
                self.tile_updated(x, y, z, tile);
            } else {
                self.update_neighbors_at(x, y, z, tile);
            }
        }
    }

    /// `setDataNoUpdate`: true wherever the place is in the world, even where no chunk is loaded.
    pub fn set_data_no_update(&mut self, x: i32, y: i32, z: i32, data: i32) -> bool {
        if !in_world(x, z) || !(0..128).contains(&y) {
            return false;
        }
        let old = self.before_no_update(x, y, z);
        self.chunk_set_data(x >> 4, z >> 4, x & 15, y, z & 15, data);
        self.after_no_update(old, true)
    }

    /// `setTile`: sets the block, then tells the listeners and the neighbours.
    pub fn set_tile(&mut self, x: i32, y: i32, z: i32, tile: i32) -> bool {
        if self.set_tile_no_update(x, y, z, tile) {
            self.tile_updated(x, y, z, tile);
            true
        } else {
            false
        }
    }

    /// `setTileAndData`: sets the block and data, then tells the listeners and the neighbours.
    pub fn set_tile_and_data(&mut self, x: i32, y: i32, z: i32, tile: i32, data: i32) -> bool {
        if self.set_tile_and_data_no_update(x, y, z, tile, data) {
            self.tile_updated(x, y, z, tile);
            true
        } else {
            false
        }
    }

    /// `sendTileUpdated`: tells the listeners the block changed.
    pub fn send_tile_updated(&mut self, x: i32, y: i32, z: i32) {
        for l in &mut self.listeners {
            l.tile_changed(x, y, z);
        }
    }

    /// `tileUpdated`: the listeners, then the neighbours.
    pub fn tile_updated(&mut self, x: i32, y: i32, z: i32, tile: i32) {
        self.send_tile_updated(x, y, z);
        self.update_neighbors_at(x, y, z, tile);
    }

    /// `lightColumnChanged`: marks a column dirty from `y0` to `y1` (in either order).
    pub fn light_column_changed(&mut self, x: i32, z: i32, y0: i32, y1: i32) {
        let (y0, y1) = if y0 > y1 { (y1, y0) } else { (y0, y1) };
        self.set_tiles_dirty(x, y0, z, x, y1, z);
    }

    pub fn set_tile_dirty(&mut self, x: i32, y: i32, z: i32) {
        for l in &mut self.listeners {
            l.set_tiles_dirty(x, y, z, x, y, z);
        }
    }

    pub fn set_tiles_dirty(&mut self, x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32) {
        for l in &mut self.listeners {
            l.set_tiles_dirty(x0, y0, z0, x1, y1, z1);
        }
    }

    /// `updateNeighborsAt`: tells the six neighbours, in Java's order (-x, +x, -y, +y, -z, +z).
    pub fn update_neighbors_at(&mut self, x: i32, y: i32, z: i32, tile: i32) {
        self.neighbor_changed(x - 1, y, z, tile);
        self.neighbor_changed(x + 1, y, z, tile);
        self.neighbor_changed(x, y - 1, z, tile);
        self.neighbor_changed(x, y + 1, z, tile);
        self.neighbor_changed(x, y, z - 1, tile);
        self.neighbor_changed(x, y, z + 1, tile);
    }

    fn neighbor_changed(&mut self, x: i32, y: i32, z: i32, type_: i32) {
        if !self.no_neighbor_update && !self.is_online {
            if let Some(block) = blocks().get(self.get_tile(x, y, z)) {
                block.neighbor_changed(self, x, y, z, type_);
            }
        }
    }

    // ---- The chunk edits that call back into the level (Java's LevelChunk methods) ------------------------------------

    /// `LevelChunk.setTileAndData(x, y, z, tile, data, react)` on the chunk at `(cx, cz)`, with chunk-local
    /// `(x, y, z)`. With `react` false the old block is not told it is going and the new one not that it came, but
    /// block entities are still swapped for the new block's kind. Where no chunk is loaded it changes nothing and
    /// answers true, as the empty chunk did.
    pub fn chunk_set_tile_and_data(
        &mut self,
        cx: i32,
        cz: i32,
        x: i32,
        y: i32,
        z: i32,
        tile: i32,
        data: i32,
        react: bool,
    ) -> bool {
        let r = blocks();
        let tile2 = tile & 0xFF;
        let Some(chunk) = self.chunks.get_mut(cx, cz) else { return empty_level_chunk::SET_TILE_RESULT };
        let old_height = chunk.get_heightmap(x, z);
        let old = chunk.get_tile(x, y, z);
        if old == tile && chunk.get_data(x, y, z) == data {
            return false;
        }
        let xo = cx * 16 + x;
        let zo = cz * 16 + z;
        chunk.set_block_raw(x, y, z, tile);
        if old != 0 && !self.is_online {
            if react {
                if let Some(block) = r.get(old) {
                    block.on_remove(self, xo, y, zo);
                }
            } else if old != tile && r.is_entity_tile[old as usize] {
                self.remove_tile_entity(xo, y, zo);
            }
        }
        self.with_chunk(cx, cz, |c| c.set_data_raw(x, y, z, data));
        if !self.dimension.has_ceiling {
            if r.light_block[tile2 as usize] != 0 {
                if y >= old_height {
                    self.recalc_height(cx, cz, x, y + 1, z);
                }
            } else if y == old_height - 1 {
                self.recalc_height(cx, cz, x, y, z);
            }
            self.update_light(LightLayer::Sky, xo, y, zo, xo, y, zo);
        }
        self.update_light(LightLayer::Block, xo, y, zo, xo, y, zo);
        self.relight_faced_light(old, tile2, xo, y, zo);
        self.light_gaps(cx, cz, x, z);
        self.with_chunk(cx, cz, |c| c.set_data_raw(x, y, z, data));
        if tile != 0 {
            if let Some(block) = r.get(tile) {
                if react {
                    block.on_place(self, xo, y, zo);
                } else if old != tile && r.is_entity_tile[tile as usize] {
                    if let Some(entity) = block.new_tile_entity() {
                        self.set_tile_entity(xo, y, zo, entity);
                    }
                }
            }
        }
        self.with_chunk(cx, cz, |c| c.unsaved = true);
        true
    }

    /// `LevelChunk.setTile` on the chunk at `(cx, cz)`. Unlike `setTileAndData` it tells the old block it is going
    /// even on a client, sets data 0, and works out the height even under a ceiling; the new block is told only off a
    /// client.
    pub fn chunk_set_tile(&mut self, cx: i32, cz: i32, x: i32, y: i32, z: i32, tile: i32) -> bool {
        let r = blocks();
        let tile2 = tile & 0xFF;
        let Some(chunk) = self.chunks.get_mut(cx, cz) else { return empty_level_chunk::SET_TILE_RESULT };
        let old_height = chunk.get_heightmap(x, z);
        let old = chunk.get_tile(x, y, z);
        if old == tile {
            return false;
        }
        let xo = cx * 16 + x;
        let zo = cz * 16 + z;
        chunk.set_block_raw(x, y, z, tile);
        if old != 0 {
            if let Some(block) = r.get(old) {
                block.on_remove(self, xo, y, zo);
            }
        }
        self.with_chunk(cx, cz, |c| c.set_data_raw(x, y, z, 0));
        if r.light_block[tile2 as usize] != 0 {
            if y >= old_height {
                self.recalc_height(cx, cz, x, y + 1, z);
            }
        } else if y == old_height - 1 {
            self.recalc_height(cx, cz, x, y, z);
        }
        self.update_light(LightLayer::Sky, xo, y, zo, xo, y, zo);
        self.update_light(LightLayer::Block, xo, y, zo, xo, y, zo);
        self.relight_faced_light(old, tile2, xo, y, zo);
        self.light_gaps(cx, cz, x, z);
        if tile != 0 && !self.is_online {
            if let Some(block) = r.get(tile) {
                block.on_place(self, xo, y, zo);
            }
        }
        self.with_chunk(cx, cz, |c| c.unsaved = true);
        true
    }

    /// `LevelChunk.setData` on the chunk at `(cx, cz)`: a block whose light comes out of one face relights when it
    /// turns.
    pub fn chunk_set_data(&mut self, cx: i32, cz: i32, x: i32, y: i32, z: i32, val: i32) {
        let Some(chunk) = self.chunks.get_mut(cx, cz) else { return };
        chunk.unsaved = true;
        let old = chunk.get_data(x, y, z);
        chunk.set_data_raw(x, y, z, val);
        let tile = chunk.get_tile(x, y, z);
        if old != val && blocks().faced_light[tile as usize] {
            self.relight_faced_light(tile, tile, cx * 16 + x, y, cz * 16 + z);
        }
    }

    fn with_chunk(&mut self, cx: i32, cz: i32, f: impl FnOnce(&mut LevelChunk)) {
        if let Some(chunk) = self.chunks.get_mut(cx, cz) {
            f(chunk);
        }
    }

    /// `LevelChunk.recalcHeight(x, yStart, z)`: moves a column's height after a block changed, fixes its sky light
    /// straight down, and asks for light updates. It reports the column to the listeners at the chunk-local `(x, z)`,
    /// as b1.7.3 did.
    fn recalc_height(&mut self, cx: i32, cz: i32, x: i32, y_start: i32, z: i32) {
        let light_block = &blocks().light_block;
        let Some(chunk) = self.chunks.get_mut(cx, cz) else { return };
        let y_old = chunk.get_heightmap(x, z);
        let y = chunk.drop_to_light_block(x, y_start.max(y_old), z);
        if y == y_old {
            return;
        }
        self.light_column_changed(x, z, y, y_old);
        let xo = cx * 16 + x;
        let zo = cz * 16 + z;
        let Some(chunk) = self.chunks.get_mut(cx, cz) else { return };
        chunk.heightmap[(z << 4 | x) as usize] = y as u8;
        if y < chunk.min_height {
            chunk.min_height = y;
        } else {
            chunk.min_height = chunk.lowest_height();
        }
        if y < y_old {
            for yy in y..y_old {
                self.light.set_sky_raw(chunk, x, yy, z, 15);
            }
        } else {
            self.update_light(LightLayer::Sky, xo, y_old, zo, xo, y, zo);
            let Some(chunk) = self.chunks.get_mut(cx, cz) else { return };
            for i in y_old..y {
                self.light.set_sky_raw(chunk, x, i, z, 0);
            }
        }
        let Some(chunk) = self.chunks.get_mut(cx, cz) else { return };
        let mut y = y;
        let mut br = 15;
        let y0 = y;
        while y > 0 && br > 0 {
            y -= 1;
            let mut block = light_block[chunk.get_tile(x, y, z) as usize];
            if block == 0 {
                block = 1;
            }
            br -= block;
            if br < 0 {
                br = 0;
            }
            self.light.set_sky_raw(chunk, x, y, z, br);
        }
        while y > 0 && light_block[chunk.get_tile(x, y - 1, z) as usize] == 0 {
            y -= 1;
        }
        if y != y0 {
            self.update_light(LightLayer::Sky, xo - 1, y, zo - 1, xo + 1, y0, zo + 1);
        }
        self.with_chunk(cx, cz, |c| c.unsaved = true);
    }

    /// `LevelChunk.lightGaps`: asks for sky light updates where the four neighbouring columns differ in height.
    fn light_gaps(&mut self, cx: i32, cz: i32, x: i32, z: i32) {
        let Some(chunk) = self.chunks.get(cx, cz) else { return };
        let height = chunk.get_heightmap(x, z);
        if self.light_gaps_of(cx * 16 + x, cz * 16 + z, height) {
            self.with_chunk(cx, cz, |c| c.unsaved = true);
        }
    }

    /// `lightGaps` for the column at world `(xo, zo)` that is `height` high. Answers whether it asked for an update,
    /// when Java marked the chunk unsaved.
    fn light_gaps_of(&mut self, xo: i32, zo: i32, height: i32) -> bool {
        let mut asked = self.light_gap(xo - 1, zo, height);
        asked |= self.light_gap(xo + 1, zo, height);
        asked |= self.light_gap(xo, zo - 1, height);
        asked |= self.light_gap(xo, zo + 1, height);
        asked
    }

    /// `LevelChunk.lightGap`: answers whether it asked for an update.
    fn light_gap(&mut self, x: i32, z: i32, source: i32) -> bool {
        let height = self.get_heightmap(x, z);
        if height > source {
            self.update_light(LightLayer::Sky, x, source, z, x, height, z);
            true
        } else if height < source {
            self.update_light(LightLayer::Sky, x, height, z, x, source, z);
            true
        } else {
            false
        }
    }

    /// `LevelChunk.relightFacedLight`: relights round a block whose light comes out of a face, when one came, went or
    /// turned.
    fn relight_faced_light(&mut self, old_tile: i32, new_tile: i32, x: i32, y: i32, z: i32) {
        let faced = &blocks().faced_light;
        if faced[old_tile as usize] || faced[new_tile as usize] {
            self.update_light(LightLayer::Block, x - 1, y - 1, z - 1, x + 1, y + 1, z + 1);
        }
    }

    /// `LevelChunk.recalcHeightmap`: the heightmap and the sky light from the top of every column, then the gaps
    /// round each column. The light engine lights the chunk again from scratch at the next [`Level::update_lights`]
    /// (not in exact runs: [`LightMode::B173`]).
    pub fn recalc_heightmap(&mut self, cx: i32, cz: i32) {
        let has_ceiling = self.dimension.has_ceiling;
        let Some(chunk) = self.chunks.get_mut(cx, cz) else { return };
        chunk.recalc_heightmap_columns(has_ceiling);
        self.light.chunk_relit(chunk);
        for x in 0..16 {
            for z in 0..16 {
                self.light_gaps(cx, cz, x, z);
            }
        }
        self.with_chunk(cx, cz, |c| c.unsaved = true);
    }

    /// `LevelChunk.recalcHeightmap` for a chunk the level does not hold yet. The level sources call it on the chunk
    /// they have just made, before the chunk cache takes it, so the level cannot see the chunk: in `lightGap` its own
    /// columns read height 0, and the light updates centred in it are dropped (WP08). Call this, then put the chunk in.
    pub fn recalc_heightmap_detached(&mut self, chunk: &mut LevelChunk) {
        chunk.recalc_heightmap_columns(self.dimension.has_ceiling);
        for x in 0..16 {
            for z in 0..16 {
                let height = chunk.get_heightmap(x, z);
                self.light_gaps_of(chunk.x * 16 + x, chunk.z * 16 + z, height);
            }
        }
        chunk.unsaved = true;
    }

    /// `LevelChunk.relightFacedLights`: relights round every faced-light block of a chunk just read.
    pub fn relight_faced_lights(&mut self, cx: i32, cz: i32) {
        let faced = &blocks().faced_light;
        let Some(chunk) = self.chunks.get(cx, cz) else { return };
        let mut places = Vec::new();
        for x in 0..16 {
            for z in 0..16 {
                for y in 0..128 {
                    if faced[chunk.get_tile(x, y, z) as usize] {
                        places.push((cx * 16 + x, y, cz * 16 + z));
                    }
                }
            }
        }
        for (wx, y, wz) in places {
            self.update_light(LightLayer::Block, wx - 1, y - 1, wz - 1, wx + 1, y + 1, wz + 1);
        }
    }

    // ---- Light reads --------------------------------------------------------------------------------------------------

    pub fn can_see_sky(&self, x: i32, y: i32, z: i32) -> bool {
        self.get_chunk(x >> 4, z >> 4).is_some_and(|c| c.is_sky_lit(x & 15, y, z & 15))
    }

    /// `getUndarkenedRawBrightness`: the light with the sky at full strength.
    pub fn get_undarkened_raw_brightness(&self, x: i32, y: i32, z: i32) -> i32 {
        if y < 0 {
            return 0;
        }
        let y = y.min(127);
        self.get_chunk(x >> 4, z >> 4).map_or(0, |c| c.get_raw_brightness(x & 15, y, z & 15, 0))
    }

    /// `getRawBrightness(x, y, z)`: with half slabs, farmland and stairs taking light from beside and above.
    pub fn get_raw_brightness(&self, x: i32, y: i32, z: i32) -> i32 {
        self.get_raw_brightness_propagate(x, y, z, true)
    }

    /// `getRawBrightness(x, y, z, propagate)`.
    pub fn get_raw_brightness_propagate(&self, x: i32, y: i32, z: i32, propagate: bool) -> i32 {
        if !in_world(x, z) {
            return 15;
        }
        if propagate {
            let id = self.get_tile(x, y, z);
            if light_color::takes_neighbour_light(id) {
                let mut br = self.get_raw_brightness_propagate(x, y + 1, z, false);
                let br1 = self.get_raw_brightness_propagate(x + 1, y, z, false);
                let br2 = self.get_raw_brightness_propagate(x - 1, y, z, false);
                let br3 = self.get_raw_brightness_propagate(x, y, z + 1, false);
                let br4 = self.get_raw_brightness_propagate(x, y, z - 1, false);
                for b in [br1, br2, br3, br4] {
                    if b > br {
                        br = b;
                    }
                }
                return br;
            }
        }
        if y < 0 {
            return 0;
        }
        let y = y.min(127);
        self.get_chunk(x >> 4, z >> 4).map_or(0, |c| c.get_raw_brightness(x & 15, y, z & 15, self.sky_darken))
    }

    /// `isSkyLit`: at or above the column's height; above the world, yes; where no chunk is loaded, no.
    pub fn is_sky_lit(&self, x: i32, y: i32, z: i32) -> bool {
        if !in_world(x, z) || y < 0 {
            return false;
        }
        if y >= 128 {
            return true;
        }
        self.get_chunk(x >> 4, z >> 4).is_some_and(|c| c.is_sky_lit(x & 15, y, z & 15))
    }

    /// `getHeightmap(x, z)`, by block position: 0 where no chunk is loaded.
    pub fn get_heightmap(&self, x: i32, z: i32) -> i32 {
        if !in_world(x, z) {
            return 0;
        }
        self.get_chunk(x >> 4, z >> 4).map_or(0, |c| c.get_heightmap(x & 15, z & 15))
    }

    /// `updateLightIfOtherThan`.
    pub fn update_light_if_other_than(&mut self, layer: LightLayer, x: i32, y: i32, z: i32, mut expected: i32) {
        if !self.dimension.has_ceiling || layer != LightLayer::Sky {
            if self.has_chunk_at(x, y, z) {
                match layer {
                    LightLayer::Sky => {
                        if self.is_sky_lit(x, y, z) {
                            expected = 15;
                        }
                    }
                    LightLayer::Block => {
                        let t = self.get_tile(x, y, z);
                        let own = own_emission_of(t);
                        if own > expected {
                            expected = own;
                        }
                    }
                }
                if self.get_brightness_layer(layer, x, y, z) != expected {
                    self.update_light(layer, x, y, z, x, y, z);
                }
            }
        }
    }

    /// `getBrightness(layer, x, y, z)`: y is clamped to the world, and outside it in x or z the layer's surrounding
    /// light is given.
    pub fn get_brightness_layer(&self, layer: LightLayer, x: i32, y: i32, z: i32) -> i32 {
        let y = y.clamp(0, 127);
        if in_world(x, z) {
            self.get_chunk(x >> 4, z >> 4).map_or(0, |c| c.get_brightness(layer, x & 15, y, z & 15))
        } else {
            layer.surrounding()
        }
    }

    /// `setBrightness(layer, x, y, z, brightness)`: also tells the listeners the block changed.
    pub fn set_brightness_layer(&mut self, layer: LightLayer, x: i32, y: i32, z: i32, brightness: i32) {
        if in_world(x, z) && (0..128).contains(&y) {
            if let Some(chunk) = self.get_chunk_mut(x >> 4, z >> 4) {
                chunk.set_brightness(layer, x & 15, y, z & 15, brightness);
                for l in &mut self.listeners {
                    l.tile_changed(x, y, z);
                }
            }
        }
    }

    /// `getRenderLight`: one layer of light as drawn: none below the world, the top's above it. (Java also set
    /// `LevelChunk.touchedSky`, the renderer's flag, WP14.)
    fn get_render_light(&self, layer: LightLayer, x: i32, y: i32, z: i32) -> i32 {
        if y < 0 {
            return 0;
        }
        let y = y.min(127);
        self.get_chunk(x >> 4, z >> 4).map_or(0, |c| c.get_brightness(layer, x & 15, y, z & 15))
    }

    pub fn is_day(&self) -> bool {
        self.sky_darken < 4
    }

    /// `updateLight(layer, box)`: asks for the light in the box to be worked out again at the next
    /// [`Level::update_lights`]. [`Level::light_request_hook`] hears every request first. Then, as in b1.7.3, sky light
    /// under a ceiling is not asked for, nor a box whose middle column (`(x0 + x1) / 2`, `(z0 + z1) / 2`) is in a chunk
    /// that is not loaded; the light engine queues the rest, joined into the last five boxes as b1.7.3 joined them.
    pub fn update_light(&mut self, layer: LightLayer, x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32) {
        if let Some(hook) = &mut self.light_request_hook {
            hook(layer, [x0, y0, z0, x1, y1, z1]);
        }
        if self.dimension.has_ceiling && layer == LightLayer::Sky {
            return;
        }
        if !self.has_chunk_at(x1.wrapping_add(x0) / 2, 64, z1.wrapping_add(z0) / 2) {
            return;
        }
        self.light.request(LightUpdate::new(layer, x0, y0, z0, x1, y1, z1));
    }

    /// `updateLights()`: settles the light (see [`crate::light::engine`]) and tells the listeners which sections'
    /// light changed. b1.7.3 worked through 499 boxes a call and answered whether any were left, so its callers looped
    /// (the server, `prepareLevel`) or came back the next frame (the client); here one call does all of it and the
    /// answer is always false.
    ///
    /// In [`LightMode::B173`] (exact runs) it is b1.7.3's own drain ([`b173::update_lights`]): up to 499 boxes, and
    /// true while boxes are left, so callers must drain where b1.7.3's callers drained (WP24's report says where).
    pub fn update_lights(&mut self) -> bool {
        if self.light.mode() == LightMode::B173 {
            return b173::update_lights(self);
        }
        self.light.run(&mut self.chunks, self.dimension.has_ceiling);
        if !self.listeners.is_empty() {
            for &(x, y, z) in self.light.changed_sections() {
                for l in &mut self.listeners {
                    l.section_light_changed(x, y, z);
                }
            }
        }
        false
    }

    /// `getPendingLightUpdates()`: the boxes waiting for [`Level::update_lights`], counted as b1.7.3 counted them.
    pub fn get_pending_light_updates(&self) -> usize {
        self.light.pending()
    }

    /// The light engine, for what its last run did ([`LightEngine::stats`]).
    pub fn light_engine(&self) -> &LightEngine {
        &self.light
    }

    pub(crate) fn light_engine_mut(&mut self) -> &mut LightEngine {
        &mut self.light
    }

    /// Which light this level keeps: the engine's, or b1.7.3's in exact runs.
    pub fn light_mode(&self) -> LightMode {
        self.light.mode()
    }

    /// Chooses the light this level keeps. A new level keeps [`LightMode::for_this_run`]; a test can choose either.
    /// Choose before the first chunk comes in: the engine's light and b1.7.3's start from different states of a chunk.
    pub fn set_light_mode(&mut self, mode: LightMode) {
        assert!(self.chunks.is_empty(), "a level's light mode is chosen before its first chunk comes in");
        self.light = LightEngine::with_mode(mode);
    }

    // ---- Collision and picking --------------------------------------------------------------------------------------

    /// `getCubes(source, box)`: the collision boxes of the blocks round `bb` (in loaded columns) that meet it, then
    /// those of the entities near it, into `boxes` (cleared first).
    pub fn get_cubes_into(&self, source: &dyn Entity, bb: &Aabb, boxes: &mut Vec<Aabb>) {
        boxes.clear();
        let x0 = mth::floor_f64(bb.x0);
        let x1 = mth::floor_f64(bb.x1 + 1.0);
        let y0 = mth::floor_f64(bb.y0);
        let y1 = mth::floor_f64(bb.y1 + 1.0);
        let z0 = mth::floor_f64(bb.z0);
        let z1 = mth::floor_f64(bb.z1 + 1.0);
        for x in x0..x1 {
            for z in z0..z1 {
                if self.has_chunk_at(x, 64, z) {
                    for y in y0 - 1..y1 {
                        if let Some(block) = blocks().get(self.get_tile(x, y, z)) {
                            block.add_aabbs(self, x, y, z, bb, boxes);
                        }
                    }
                }
            }
        }
        let rr = 0.25;
        super::with_entity_query(|near| {
            self.get_entities_into(Some(source.id()), &bb.grow(rr, rr, rr), near);
            for &id in near.iter() {
                let Some(e) = self.entities.get(id) else { continue };
                if let Some(b) = e.get_collide_box() {
                    if b.intersects(bb) {
                        boxes.push(b);
                    }
                }
                if let Some(b) = source.get_collide_against_box(e) {
                    if b.intersects(bb) {
                        boxes.push(b);
                    }
                }
            }
        });
    }

    /// `getCubes(source, box)`, into a new list.
    pub fn get_cubes(&self, source: &dyn Entity, bb: &Aabb) -> Vec<Aabb> {
        let mut boxes = Vec::new();
        self.get_cubes_into(source, bb, &mut boxes);
        boxes
    }

    /// `clip(a, b, liquid, solidOnly)`: the first block face the ray from `a` to `b` hits, stepping block by block,
    /// at most 200 steps. `liquid` lets it stop at liquid sources; `solid_only` skips blocks without a collision box.
    /// (Java moved the caller's `a` along the ray; no caller used it after.)
    pub fn clip(&self, a: Vec3, b: Vec3, liquid: bool, solid_only: bool) -> Option<HitResult> {
        let mut a = a;
        if a.x.is_nan() || a.y.is_nan() || a.z.is_nan() {
            return None;
        }
        if b.x.is_nan() || b.y.is_nan() || b.z.is_nan() {
            return None;
        }
        let x_tile1 = mth::floor_f64(b.x);
        let y_tile1 = mth::floor_f64(b.y);
        let z_tile1 = mth::floor_f64(b.z);
        let mut x_tile0 = mth::floor_f64(a.x);
        let mut y_tile0 = mth::floor_f64(a.y);
        let mut z_tile0 = mth::floor_f64(a.z);
        if let Some(h) = self.clip_block(x_tile0, y_tile0, z_tile0, a, b, liquid, solid_only) {
            return Some(h);
        }
        let mut max_iterations = 200;
        loop {
            let go_on = max_iterations >= 0;
            max_iterations -= 1;
            if !go_on {
                return None;
            }
            if a.x.is_nan() || a.y.is_nan() || a.z.is_nan() {
                return None;
            }
            if x_tile0 == x_tile1 && y_tile0 == y_tile1 && z_tile0 == z_tile1 {
                return None;
            }
            let mut has_x = true;
            let mut has_y = true;
            let mut has_z = true;
            let mut x_clip = 999.0;
            let mut y_clip = 999.0;
            let mut z_clip = 999.0;
            if x_tile1 > x_tile0 {
                x_clip = x_tile0 as f64 + 1.0;
            } else if x_tile1 < x_tile0 {
                x_clip = x_tile0 as f64 + 0.0;
            } else {
                has_x = false;
            }
            if y_tile1 > y_tile0 {
                y_clip = y_tile0 as f64 + 1.0;
            } else if y_tile1 < y_tile0 {
                y_clip = y_tile0 as f64 + 0.0;
            } else {
                has_y = false;
            }
            if z_tile1 > z_tile0 {
                z_clip = z_tile0 as f64 + 1.0;
            } else if z_tile1 < z_tile0 {
                z_clip = z_tile0 as f64 + 0.0;
            } else {
                has_z = false;
            }
            let mut x_dist = 999.0;
            let mut y_dist = 999.0;
            let mut z_dist = 999.0;
            let xd = b.x - a.x;
            let yd = b.y - a.y;
            let zd = b.z - a.z;
            if has_x {
                x_dist = (x_clip - a.x) / xd;
            }
            if has_y {
                y_dist = (y_clip - a.y) / yd;
            }
            if has_z {
                z_dist = (z_clip - a.z) / zd;
            }
            let face;
            if x_dist < y_dist && x_dist < z_dist {
                face = if x_tile1 > x_tile0 { 4 } else { 5 };
                a.x = x_clip;
                a.y += yd * x_dist;
                a.z += zd * x_dist;
            } else if y_dist < z_dist {
                face = if y_tile1 > y_tile0 { 0 } else { 1 };
                a.x += xd * y_dist;
                a.y = y_clip;
                a.z += zd * y_dist;
            } else {
                face = if z_tile1 > z_tile0 { 2 } else { 3 };
                a.x += xd * z_dist;
                a.y += yd * z_dist;
                a.z = z_clip;
            }
            x_tile0 = mth::floor_f64(a.x);
            if face == 5 {
                x_tile0 -= 1;
            }
            y_tile0 = mth::floor_f64(a.y);
            if face == 1 {
                y_tile0 -= 1;
            }
            z_tile0 = mth::floor_f64(a.z);
            if face == 3 {
                z_tile0 -= 1;
            }
            if let Some(h) = self.clip_block(x_tile0, y_tile0, z_tile0, a, b, liquid, solid_only) {
                return Some(h);
            }
        }
    }

    /// One block of [`Level::clip`]. An id without a block (Java threw there) is passed through.
    fn clip_block(
        &self,
        x: i32,
        y: i32,
        z: i32,
        a: Vec3,
        b: Vec3,
        liquid: bool,
        solid_only: bool,
    ) -> Option<HitResult> {
        let t = self.get_tile(x, y, z);
        let data = self.get_data(x, y, z);
        let block = blocks().get(t)?;
        if (!solid_only || block.get_aabb(self, x, y, z).is_some()) && t > 0 && block.may_pick_data(data, liquid) {
            block.clip(self, x, y, z, a, b)
        } else {
            None
        }
    }

    // ---- Block entities -------------------------------------------------------------------------------------------

    /// `getTileEntity` as the level had it: makes a missing block entity for an entity block (through the block's
    /// `onPlace`), and drops one marked removed. Reads through [`LevelSource::get_tile_entity`] do neither.
    pub fn get_tile_entity_mut(&mut self, x: i32, y: i32, z: i32) -> Option<&mut (dyn BlockEntity + 'static)> {
        if !self.prepare_tile_entity(x, y, z) {
            return None;
        }
        self.get_chunk_mut(x >> 4, z >> 4)?.get_block_entity_mut(x & 15, y, z & 15)
    }

    /// The lazy part of `LevelChunk.getTileEntity`. Whether a usable block entity is there after.
    fn prepare_tile_entity(&mut self, x: i32, y: i32, z: i32) -> bool {
        let (cx, cz, lx, lz) = (x >> 4, z >> 4, x & 15, z & 15);
        let pos = BlockPos::new(lx, y, lz);
        let Some(chunk) = self.chunks.get(cx, cz) else { return false };
        if chunk.block_entities.is_taken(pos) {
            return false;
        }
        if !chunk.block_entities.contains(pos) {
            let t = chunk.get_tile(lx, y, lz);
            if !blocks().is_entity_tile[t as usize] {
                return false;
            }
            blocks().block(t).on_place(self, cx * 16 + lx, y, cz * 16 + lz);
        }
        let Some(chunk) = self.chunks.get_mut(cx, cz) else { return false };
        match chunk.block_entities.get(pos) {
            Some(entity) if entity.is_removed() => {
                chunk.block_entities.remove(pos);
                false
            }
            Some(_) => true,
            None => false,
        }
    }

    /// `setTileEntity(x, y, z, te)`: lists it to tick and places it in its chunk; while block entities are ticking, it
    /// waits until they are done. A removed one is ignored.
    pub fn set_tile_entity(&mut self, x: i32, y: i32, z: i32, mut entity: Box<dyn BlockEntity>) {
        if entity.is_removed() {
            return;
        }
        if self.updating_tile_entities {
            let base = entity.base_mut();
            base.x = x;
            base.y = y;
            base.z = z;
            self.pending_tile_entities.push(entity);
        } else {
            self.list_tile_entity(x, y, z, &mut entity);
            self.place_tile_entity(x, y, z, entity);
        }
    }

    /// Adds a block entity to `tileEntityList`, giving it a serial if it has none.
    fn list_tile_entity(&mut self, x: i32, y: i32, z: i32, entity: &mut Box<dyn BlockEntity>) {
        if entity.base().serial == 0 {
            entity.base_mut().serial = self.next_block_entity_serial;
            self.next_block_entity_serial += 1;
        }
        self.tile_entity_list.push((BlockPos::new(x, y, z), entity.base().serial));
    }

    /// `LevelChunk.setTileEntity`. What it displaces, or a block entity it refuses, stays alive as an orphan while
    /// the list still has it, as the Java object did.
    fn place_tile_entity(&mut self, x: i32, y: i32, z: i32, entity: Box<dyn BlockEntity>) {
        let outcome = match self.chunks.get_mut(x >> 4, z >> 4) {
            Some(chunk) => chunk.set_block_entity(x & 15, y, z & 15, entity),
            None => Err(entity),
        };
        let left = match outcome {
            Ok(replaced) => replaced,
            Err(refused) => Some(refused),
        };
        if let Some(left) = left {
            self.keep_if_listed(left);
        }
    }

    fn keep_if_listed(&mut self, entity: Box<dyn BlockEntity>) {
        let serial = entity.base().serial;
        if serial != 0 && self.tile_entity_list.iter().any(|&(_, s)| s == serial) {
            self.orphan_block_entities.insert(serial, entity);
        }
    }

    /// `removeTileEntity`: while block entities tick, only marks it removed; otherwise takes it off the list and out
    /// of its chunk. Returns what came out of the chunk.
    pub fn remove_tile_entity(&mut self, x: i32, y: i32, z: i32) -> Option<Box<dyn BlockEntity>> {
        let pos = BlockPos::new(x, y, z);
        if let Some((ticking_pos, _, removed)) = &mut self.ticking_block_entity {
            if *ticking_pos == pos && self.updating_tile_entities {
                *removed = true;
                return None;
            }
        }
        let present = self.prepare_tile_entity(x, y, z);
        if present && self.updating_tile_entities {
            if let Some(entity) = self.get_chunk_mut(x >> 4, z >> 4)?.get_block_entity_mut(x & 15, y, z & 15) {
                entity.set_removed();
            }
            return None;
        }
        if present {
            let serial = self.get_chunk(x >> 4, z >> 4)?.get_block_entity(x & 15, y, z & 15).map(|e| e.base().serial);
            if let Some(serial) = serial {
                if let Some(i) = self.tile_entity_list.iter().position(|&(_, s)| s == serial) {
                    self.tile_entity_list.remove(i);
                }
            }
        }
        self.get_chunk_mut(x >> 4, z >> 4)?.remove_block_entity(x & 15, y, z & 15)
    }

    /// `tileEntityChanged`: marks the chunk unsaved and tells the listeners.
    pub fn tile_entity_changed(&mut self, x: i32, y: i32, z: i32, entity: &dyn BlockEntity) {
        if self.has_chunk_at(x, y, z) {
            self.with_chunk(x >> 4, z >> 4, |c| c.mark_unsaved());
        }
        for l in &mut self.listeners {
            l.tile_entity_changed(x, y, z, entity);
        }
    }

    /// `tileEntityChanged` for the block entity at its place, if there is one (its `setChanged`, for a caller that has
    /// let go of it). Clears its [`BlockEntityBase::changed`](crate::block_entity::BlockEntityBase::changed).
    pub fn tile_entity_changed_at(&mut self, x: i32, y: i32, z: i32) {
        if self.has_chunk_at(x, y, z) {
            self.with_chunk(x >> 4, z >> 4, |c| c.mark_unsaved());
        }
        let Some(chunk) = self.chunks.get_mut(x >> 4, z >> 4) else { return };
        let Some(entity) = chunk.block_entities.get_mut(BlockPos::new(x & 15, y, z & 15)) else { return };
        entity.base_mut().changed = false;
        for l in &mut self.listeners {
            l.tile_entity_changed(x, y, z, &**entity);
        }
    }

    /// `te.clearRemoved(); level.setTileEntity(x, y, z, te)` where `te` is the block entity ticking now, at its own
    /// place: the furnace's `setLit` does it to itself while its block is swapped under it. Java's ticking object was
    /// still in its chunk and joined the pending list after the new block's fresh block entity; so here it is not
    /// put back after its tick but goes to the end of the pending list, and ends up in its chunk with the fresh one
    /// listed beside it, as in Java. Returns false (and does nothing) if that block entity is not ticking.
    pub fn set_ticking_tile_entity_again(&mut self, x: i32, y: i32, z: i32) -> bool {
        match &mut self.ticking_block_entity {
            Some((pos, _, removed)) if self.updating_tile_entities && *pos == BlockPos::new(x, y, z) => {
                *removed = false;
                self.requeue_ticking_block_entity = true;
                true
            }
            _ => false,
        }
    }

    /// `LevelChunk.load()`: the chunk's block entities join the ticking list (in the chunk's order), and its entities
    /// join the level (they must be in the arena already).
    pub fn load_chunk(&mut self, cx: i32, cz: i32) {
        let Some(chunk) = self.chunks.get_mut(cx, cz) else { return };
        chunk.loaded = true;
        let mut places = Vec::new();
        for (pos, entity) in chunk.block_entities.iter_mut() {
            if entity.base().serial == 0 {
                entity.base_mut().serial = self.next_block_entity_serial;
                self.next_block_entity_serial += 1;
            }
            places.push((BlockPos::new(cx * 16 + pos.x, pos.y, cz * 16 + pos.z), entity.base().serial));
        }
        let ids: Vec<EntityId> = chunk.entity_blocks.iter().flatten().copied().collect();
        // addTileEntities: while ticking, they wait in the pending list; here, by place, after the tick.
        self.tile_entity_list.extend(places);
        for id in ids {
            self.entities.order.push(id);
            self.entity_added(id);
        }
    }

    /// `LevelChunk.unload()`: its block entities are marked removed and its entities leave at the next entity tick.
    pub fn unload_chunk(&mut self, cx: i32, cz: i32) {
        let Some(chunk) = self.chunks.get_mut(cx, cz) else { return };
        chunk.loaded = false;
        for (_, entity) in chunk.block_entities.iter_mut() {
            entity.set_removed();
        }
        let ids: Vec<EntityId> = chunk.entity_blocks.iter().flatten().copied().collect();
        self.entities_to_remove.extend(ids);
    }

    // ---- Entities -----------------------------------------------------------------------------------------------------

    /// `addEntity`: puts an entity in its chunk and the level, unless its chunk is not loaded (players always go in).
    /// Returns whether it was added; if not, the entity is dropped.
    pub fn add_entity(&mut self, mut entity: Box<dyn Entity>) -> bool {
        let xc = mth::floor_f64(entity.base().x / 16.0);
        let zc = mth::floor_f64(entity.base().z / 16.0);
        let forced = entity.is_player();
        if !forced && !self.entities_everywhere && !self.has_chunk(xc, zc) {
            return false;
        }
        let id = entity.id();
        let is_player = entity.is_player();
        if let Some(chunk) = self.chunks.get_mut(xc, zc) {
            chunk.add_entity(entity.base_mut());
        }
        self.entities.insert(entity);
        if is_player {
            self.players.push(id);
            self.update_sleeping_player_list(None);
        }
        self.entities.order.push(id);
        self.entity_added(id);
        true
    }

    fn entity_added(&mut self, id: EntityId) {
        if let Some(e) = self.entities.get_mut(id) {
            for l in &mut self.listeners {
                l.entity_added_mut(e);
            }
        }
    }

    fn entity_removed(&mut self, entity: &dyn Entity) {
        for l in &mut self.listeners {
            l.entity_removed(entity);
        }
    }

    /// `getEntities(except, bb)`: the entities in the chunks round `bb` whose boxes meet it, in chunk and section
    /// order, into `out` (cleared first). Entities taken out of the arena are not found.
    pub fn get_entities_into(&self, except: Option<EntityId>, bb: &Aabb, out: &mut Vec<EntityId>) {
        out.clear();
        let xc0 = mth::floor_f64((bb.x0 - 2.0) / 16.0);
        let xc1 = mth::floor_f64((bb.x1 + 2.0) / 16.0);
        let zc0 = mth::floor_f64((bb.z0 - 2.0) / 16.0);
        let zc1 = mth::floor_f64((bb.z1 + 2.0) / 16.0);
        for xc in xc0..=xc1 {
            for zc in zc0..=zc1 {
                let Some(chunk) = self.get_chunk(xc, zc) else { continue };
                for yc in LevelChunk::entity_sections_for(bb.y0, bb.y1) {
                    for &id in &chunk.entity_blocks[yc] {
                        if Some(id) != except {
                            if let Some(e) = self.entities.get(id) {
                                if e.base().bb.intersects(bb) {
                                    out.push(id);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// `removeAllPendingEntityRemovals`: the entities of unloaded chunks leave the level now, out of their chunks, the
    /// listeners told. The entity tick starts with it; the client's respawn calls it too (WP13).
    pub fn remove_all_pending_entity_removals(&mut self) {
        let to_remove = std::mem::take(&mut self.entities_to_remove);
        self.entities.order.retain(|id| !to_remove.contains(id));
        for &id in &to_remove {
            if let Some(e) = self.entities.get(id) {
                let (in_chunk, xc, zc, yc) = (e.base().in_chunk, e.base().x_chunk, e.base().z_chunk, e.base().y_chunk);
                if in_chunk {
                    self.with_chunk(xc, zc, |c| c.remove_entity(id, yc));
                }
            }
        }
        for &id in &to_remove {
            if let Some(e) = self.entities.remove(id) {
                self.entity_removed(&*e);
                self.entities.bury(e);
            }
        }
    }

    /// `removeEntityImmediately(e)` (the server's respawn): the entity leaves the level now, from the arena or its
    /// grave: removed, out of the player list, its chunk and the tick order, the listeners told. Returns it.
    pub fn remove_entity_immediately(&mut self, id: EntityId) -> Option<Box<dyn Entity>> {
        let mut e = self.entities.take(id)?;
        e.remove(self);
        if e.is_player() {
            self.players.retain(|&p| p != id);
            self.update_sleeping_player_list(None);
        }
        let b = e.base();
        if b.in_chunk && self.has_chunk(b.x_chunk, b.z_chunk) {
            let (xc, zc, yc) = (b.x_chunk, b.z_chunk, b.y_chunk);
            self.with_chunk(xc, zc, |c| c.remove_entity(id, yc));
        }
        self.entities.order.retain(|&o| o != id);
        self.entity_removed(&*e);
        Some(e)
    }

    /// `tickEntities`: the level entities, then dropping the entities of unloaded chunks, then every entity in order
    /// (each taken out of the arena to tick), then the block entities, then the block entities that waited.
    pub fn tick_entities(&mut self) {
        self.entities.tick_graveyard(&self.players);
        let mut i = 0;
        while i < self.level_entities.len() {
            let mut e = self.level_entities.remove(i);
            e.tick(self);
            if !e.base().removed {
                self.level_entities.insert(i, e);
                i += 1;
            }
        }

        self.remove_all_pending_entity_removals();

        let mut i = 0;
        while i < self.entities.order.len() {
            let id = self.entities.order[i];
            let Some(e) = self.entities.get(id) else {
                i += 1;
                continue;
            };
            if let Some(vehicle) = e.base().riding {
                let still_riding =
                    self.entities.get(vehicle).is_some_and(|v| !v.base().removed && v.base().rider == Some(id));
                if still_riding {
                    i += 1;
                    continue;
                }
                if let Some(v) = self.entities.get_mut(vehicle) {
                    v.base_mut().rider = None;
                }
                if let Some(e) = self.entities.get_mut(id) {
                    e.base_mut().riding = None;
                }
            }
            if !self.entities.get(id).is_some_and(|e| e.base().removed) {
                self.tick_entity(id, true);
            }
            if self.entities.get(id).is_none_or(|e| e.base().removed) {
                if let Some(e) = self.entities.remove(id) {
                    let b = e.base();
                    if b.in_chunk {
                        let (xc, zc, yc) = (b.x_chunk, b.z_chunk, b.y_chunk);
                        self.with_chunk(xc, zc, |c| c.remove_entity(id, yc));
                    }
                    if let Some(at) = self.entities.order.iter().position(|&o| o == id) {
                        self.entities.order.remove(at);
                        if at < i {
                            i -= 1;
                        }
                    }
                    self.entity_removed(&*e);
                    self.entities.bury(e);
                    continue;
                }
            }
            i += 1;
        }

        self.tick_block_entities();
    }

    /// `tick(Entity e, boolean actual)`: one entity's tick, out of the arena, if the chunks within 32 blocks are
    /// loaded; then the NaN guards, its move between chunk sections, and its rider's tick.
    pub fn tick_entity(&mut self, id: EntityId, actual: bool) {
        if self.server_tick_rules {
            let Some(e) = self.entities.get(id) else { return };
            let kind = e.kind();
            if !self.spawn_friendlies && (kind.is_animal() || kind.is_water_animal()) {
                self.with_entity(id, |e, level| e.remove(level));
            }
            let ridden_by_player =
                self.entities.get(id).and_then(|e| e.base().rider).is_some_and(|r| self.players.contains(&r));
            if ridden_by_player {
                return;
            }
        }
        self.tick_entity_always(id, actual);
    }

    /// `tickAlways(e, actual)` (the server's): [`Self::tick_entity`] without the server's rules.
    pub fn tick_entity_always(&mut self, id: EntityId, actual: bool) {
        let Some(mut e) = self.entities.take(id) else { return };
        let xc = mth::floor_f64(e.base().x);
        let zc = mth::floor_f64(e.base().z);
        let r = 32;
        if !actual || self.entities_everywhere || self.has_chunks_at(xc - r, 0, zc - r, xc + r, 128, zc + r) {
            {
                let b = e.base_mut();
                b.x_old = b.x;
                b.y_old = b.y;
                b.z_old = b.z;
                b.y_rot_o = b.y_rot;
                b.x_rot_o = b.x_rot;
            }
            if actual && e.base().in_chunk {
                if e.base().riding.is_some() {
                    e.ride_tick(self);
                } else {
                    e.tick(self);
                }
            }
            {
                let b = e.base_mut();
                if !b.x.is_finite() {
                    b.x = b.x_old;
                }
                if !b.y.is_finite() {
                    b.y = b.y_old;
                }
                if !b.z.is_finite() {
                    b.z = b.z_old;
                }
                if !b.x_rot.is_finite() {
                    b.x_rot = b.x_rot_o;
                }
                if !b.y_rot.is_finite() {
                    b.y_rot = b.y_rot_o;
                }
            }
            let xcn = mth::floor_f64(e.base().x / 16.0);
            let ycn = mth::floor_f64(e.base().y / 16.0);
            let zcn = mth::floor_f64(e.base().z / 16.0);
            let b = e.base();
            if !b.in_chunk || b.x_chunk != xcn || b.y_chunk != ycn || b.z_chunk != zcn {
                if b.in_chunk && self.has_chunk(b.x_chunk, b.z_chunk) {
                    let (xc, zc, yc) = (b.x_chunk, b.z_chunk, b.y_chunk);
                    self.with_chunk(xc, zc, |c| c.remove_entity(id, yc));
                }
                if let Some(chunk) = self.chunks.get_mut(xcn, zcn) {
                    e.base_mut().in_chunk = true;
                    chunk.add_entity(e.base_mut());
                } else {
                    e.base_mut().in_chunk = self.entities_everywhere;
                }
            }
        }
        let rider = if actual && e.base().in_chunk { e.base().rider } else { None };
        self.entities.put_back(e);
        if let Some(rider) = rider {
            let rides = self.entities.get(rider).is_some_and(|r| !r.base().removed && r.base().riding == Some(id));
            if rides {
                self.tick_entity(rider, true);
            } else {
                if let Some(r) = self.entities.get_mut(rider) {
                    r.base_mut().riding = None;
                }
                if let Some(e) = self.entities.get_mut(id) {
                    e.base_mut().rider = None;
                }
            }
        }
    }

    /// The block entity part of `tickEntities`. Each listed block entity is taken out of its chunk (keeping its place
    /// in the chunk's order) or the orphans, ticked unless removed, and put back; a removed one leaves the list and
    /// its chunk. Then the ones set while this ran are placed.
    fn tick_block_entities(&mut self) {
        self.updating_tile_entities = true;
        let mut i = 0;
        while i < self.tile_entity_list.len() {
            let (pos, serial) = self.tile_entity_list[i];
            let local = BlockPos::new(pos.x & 15, pos.y, pos.z & 15);
            let in_chunk = self
                .get_chunk(pos.x >> 4, pos.z >> 4)
                .and_then(|c| c.block_entities.get(local))
                .is_some_and(|e| e.base().serial == serial);
            let taken = if in_chunk {
                self.get_chunk_mut(pos.x >> 4, pos.z >> 4).and_then(|c| c.block_entities.take(local))
            } else {
                self.orphan_block_entities.remove(&serial)
            };
            let Some(mut entity) = taken else {
                // Its chunk is gone: Java's object would have been marked removed on unload.
                self.tile_entity_list.remove(i);
                continue;
            };
            let mut requeue = false;
            if !entity.is_removed() {
                self.ticking_block_entity = Some((pos, serial, false));
                entity.tick(self);
                requeue = std::mem::take(&mut self.requeue_ticking_block_entity);
                if let Some((_, _, true)) = self.ticking_block_entity.take() {
                    entity.set_removed();
                }
            }
            let (ex, ey, ez) = (entity.base().x, entity.base().y, entity.base().z);
            if entity.base().changed {
                entity.base_mut().changed = false;
                self.tile_entity_changed(ex, ey, ez, &*entity);
            }
            if requeue && !entity.is_removed() {
                // Its chunk entry stays taken until the pending list places it again.
                self.pending_tile_entities.push(entity);
                i += 1;
                continue;
            }
            let removed = entity.is_removed();
            if in_chunk {
                let back = match self.get_chunk_mut(pos.x >> 4, pos.z >> 4) {
                    Some(c) => c.block_entities.put_back(local, entity),
                    None => Err(entity),
                };
                if let Err(entity) = back {
                    if !removed {
                        self.orphan_block_entities.insert(serial, entity);
                    }
                }
            } else if !removed {
                self.orphan_block_entities.insert(serial, entity);
            }
            if removed {
                self.tile_entity_list.remove(i);
                if let Some(chunk) = self.get_chunk_mut(ex >> 4, ez >> 4) {
                    chunk.remove_block_entity(ex & 15, ey, ez & 15);
                }
                continue;
            }
            i += 1;
        }
        self.updating_tile_entities = false;
        for mut entity in std::mem::take(&mut self.pending_tile_entities) {
            if !entity.is_removed() {
                let serial = entity.base().serial;
                let (x, y, z) = (entity.base().x, entity.base().y, entity.base().z);
                if serial == 0 || !self.tile_entity_list.iter().any(|&(_, s)| s == serial) {
                    self.list_tile_entity(x, y, z, &mut entity);
                }
                self.place_tile_entity(x, y, z, entity);
                self.send_tile_updated(x, y, z);
            }
        }
    }

    /// Drops the item `item` as an entity at `(x, y, z)`, with a pickup delay (`Tile.popResource`).
    pub fn spawn_item_entity(&mut self, x: f64, y: f64, z: f64, item: ItemStack, throw_time: i32) {
        let mut e = crate::entity::item::ItemEntity::new(self, x, y, z, item);
        e.throw_time = throw_time;
        self.add_entity(Box::new(e));
    }

    // ---- Scheduled ticks ----------------------------------------------------------------------------------------------

    /// `addToTickNextTick`: ticks the block at `(x, y, z)` after `tick_delay` ticks, unless one is waiting for the same
    /// place and block, and only where the chunks within 8 blocks are loaded. With `insta_tick` it ticks at once.
    pub fn add_to_tick_next_tick(&mut self, x: i32, y: i32, z: i32, tile_id: i32, tick_delay: i32) {
        let mut td = self.scheduled_ticks.make(x, y, z, tile_id);
        let r = 8;
        if self.insta_tick {
            if self.has_chunks_at(td.x - r, td.y - r, td.z - r, td.x + r, td.y + r, td.z + r) {
                let id = self.get_tile(td.x, td.y, td.z);
                if id == td.tile_id && id > 0 {
                    blocks().block(id).tick(self, td.x, td.y, td.z);
                }
            }
        } else if self.has_chunks_at(x - r, y - r, z - r, x + r, y + r, z + r) {
            if tile_id > 0 {
                td.delay = tick_delay as i64 + self.get_tick_time();
            }
            self.scheduled_ticks.add(td);
        }
    }

    /// `tickPendingTicks(force)`: up to 1000 due ticks (all of them up to 1000 with `force`). Whether any are left.
    pub fn tick_pending_ticks(&mut self, force: bool) -> bool {
        let mut count = self.scheduled_ticks.len();
        assert_eq!(count, self.scheduled_ticks.set_len(), "TickNextTick list out of synch");
        if count > 1000 {
            count = 1000;
        }
        for _ in 0..count {
            let Some(td) = self.scheduled_ticks.first() else { break };
            if !force && td.delay > self.get_tick_time() {
                break;
            }
            self.scheduled_ticks.remove(&td);
            let r = 8;
            if self.has_chunks_at(td.x - r, td.y - r, td.z - r, td.x + r, td.y + r, td.z + r) {
                let id = self.get_tile(td.x, td.y, td.z);
                if id == td.tile_id && id > 0 {
                    blocks().block(id).tick(self, td.x, td.y, td.z);
                }
            }
        }
        !self.scheduled_ticks.is_empty()
    }

    // ---- Signals ------------------------------------------------------------------------------------------------------

    pub fn get_direct_signal(&self, x: i32, y: i32, z: i32, dir: i32) -> bool {
        let t = self.get_tile(x, y, z);
        t != 0 && blocks().get(t).is_some_and(|b| b.get_direct_signal(self, x, y, z, dir))
    }

    pub fn has_direct_signal(&self, x: i32, y: i32, z: i32) -> bool {
        self.get_direct_signal(x, y - 1, z, 0)
            || self.get_direct_signal(x, y + 1, z, 1)
            || self.get_direct_signal(x, y, z - 1, 2)
            || self.get_direct_signal(x, y, z + 1, 3)
            || self.get_direct_signal(x - 1, y, z, 4)
            || self.get_direct_signal(x + 1, y, z, 5)
    }

    pub fn get_signal(&self, x: i32, y: i32, z: i32, dir: i32) -> bool {
        if self.is_solid_tile(x, y, z) {
            return self.has_direct_signal(x, y, z);
        }
        let t = self.get_tile(x, y, z);
        t != 0 && blocks().get(t).is_some_and(|b| b.get_signal(self, x, y, z, dir))
    }

    pub fn has_neighbor_signal(&self, x: i32, y: i32, z: i32) -> bool {
        self.get_signal(x, y - 1, z, 0)
            || self.get_signal(x, y + 1, z, 1)
            || self.get_signal(x, y, z - 1, 2)
            || self.get_signal(x, y, z + 1, 3)
            || self.get_signal(x - 1, y, z, 4)
            || self.get_signal(x + 1, y, z, 5)
    }

    // ---- Events, sounds and listeners -------------------------------------------------------------------------------

    pub fn add_listener(&mut self, listener: Box<dyn LevelListener>) {
        self.listeners.push(listener);
    }

    /// Takes the listeners out (Java's `removeListener`, for all of them at once).
    pub fn take_listeners(&mut self) -> Vec<Box<dyn LevelListener>> {
        std::mem::take(&mut self.listeners)
    }

    pub fn listeners_mut(&mut self) -> &mut [Box<dyn LevelListener>] {
        &mut self.listeners
    }

    /// `tileEvent`: a block event (a note, a piston move, a chest lid) for the block there.
    pub fn tile_event(&mut self, x: i32, y: i32, z: i32, b0: i32, b1: i32) {
        let t = self.get_tile(x, y, z);
        if t > 0 {
            if let Some(block) = blocks().get(t) {
                block.trigger_event(self, x, y, z, b0, b1);
            }
        }
        // ServerLevel.tileEvent: then the players near it hear of it.
        for l in &mut self.listeners {
            l.tile_event(x, y, z, b0, b1);
        }
    }

    pub fn level_event(&mut self, source: Option<EntityId>, type_: i32, x: i32, y: i32, z: i32, data: i32) {
        for l in &mut self.listeners {
            l.level_event(source, type_, x, y, z, data);
        }
    }

    pub fn play_sound(&mut self, x: f64, y: f64, z: f64, name: &str, volume: f32, pitch: f32) {
        for l in &mut self.listeners {
            l.play_sound(name, x, y, z, volume, pitch);
        }
    }

    /// `playSound(entity, ...)`: at the entity's feet (its y less its height offset).
    pub fn play_sound_at(&mut self, entity: &dyn Entity, name: &str, volume: f32, pitch: f32) {
        let b = entity.base();
        let y = b.y - b.height_offset as f64;
        for l in &mut self.listeners {
            l.play_sound(name, b.x, y, b.z, volume, pitch);
        }
    }

    pub fn play_streaming_music(&mut self, name: &str, x: i32, y: i32, z: i32) {
        for l in &mut self.listeners {
            l.play_streaming_music(name, x, y, z);
        }
    }

    pub fn add_particle(&mut self, id: &str, x: f64, y: f64, z: f64, xd: f64, yd: f64, zd: f64) {
        for l in &mut self.listeners {
            l.add_particle(id, x, y, z, xd, yd, zd);
        }
    }

    // ---- Time and weather ---------------------------------------------------------------------------------------------

    pub fn get_seed(&self) -> i64 {
        self.info.seed
    }

    pub fn get_time(&self) -> i64 {
        self.info.time
    }

    pub fn set_time(&mut self, time: i64) {
        self.info.time = time;
    }

    /// `setTimeAndMoveTicks(time)`: the clock jumps, and the waiting block ticks with it, so each stays as far off.
    pub fn set_time_and_move_ticks(&mut self, time: i64) {
        let by = time - self.info.time;
        self.scheduled_ticks.shift(by);
        self.set_time(time);
    }

    /// PrimeCraft's `getTickTime`: the clock less what fast time added, for what goes at the pace of the ticks.
    pub fn get_tick_time(&self) -> i64 {
        self.info.time - self.skipped_ticks
    }

    /// `mayInteract(player, x, y, z)`: whether the player may change the block. A dedicated server's level keeps
    /// all but its operators off the blocks near the spawn ([`Level::interact_rule`]).
    pub fn may_interact(&self, player: &dyn Entity, x: i32, y: i32, z: i32) -> bool {
        match &self.interact_rule {
            Some(rule) => rule(self, player, x, y, z),
            None => true,
        }
    }

    /// `setSavedData(id, data)`.
    pub fn set_saved_data(&mut self, id: &str, data: Box<dyn SavedData>) {
        self.saved_data.set_saved_data(id, data);
    }

    /// `getSavedData(clazz, id)`.
    pub fn get_saved_data(&mut self, id: &str, make: SavedDataFactory<'_>) -> Option<&mut dyn SavedData> {
        self.saved_data.get_saved_data(id, make)
    }

    /// `getNextSavedDataId(id)`.
    pub fn get_next_saved_data_id(&mut self, id: &str) -> i32 {
        self.saved_data.get_next_saved_data_id(id)
    }

    pub fn get_shared_spawn_pos(&self) -> BlockPos {
        BlockPos::new(self.info.x_spawn, self.info.y_spawn, self.info.z_spawn)
    }

    pub fn set_spawn_pos(&mut self, pos: BlockPos) {
        self.info.x_spawn = pos.x;
        self.info.y_spawn = pos.y;
        self.info.z_spawn = pos.z;
    }

    pub fn get_rain_level(&self, a: f32) -> f32 {
        self.o_rain_level + (self.rain_level - self.o_rain_level) * a
    }

    pub fn get_thunder_level(&self, a: f32) -> f32 {
        (self.o_thunder_level + (self.thunder_level - self.o_thunder_level) * a) * self.get_rain_level(a)
    }

    pub fn set_rain_level(&mut self, level: f32) {
        self.o_rain_level = level;
        self.rain_level = level;
    }

    pub fn set_thunder_level(&mut self, level: f32) {
        self.o_thunder_level = level;
        self.thunder_level = level;
    }

    pub fn is_thundering(&self) -> bool {
        self.get_thunder_level(1.0) as f64 > 0.9
    }

    pub fn is_raining(&self) -> bool {
        self.get_rain_level(1.0) as f64 > 0.2
    }

    // ---- Network ------------------------------------------------------------------------------------------------------

    /// `setBlocksAndData`: a box of blocks, data and light as the network sends them, chunk by chunk, each marked dirty.
    /// Where no chunk is loaded the bytes are skipped, as the empty chunk did.
    pub fn set_blocks_and_data(&mut self, x: i32, y: i32, z: i32, xs: i32, ys: i32, zs: i32, data: &[u8]) {
        let xc0 = x >> 4;
        let zc0 = z >> 4;
        let xc1 = (x + xs - 1) >> 4;
        let zc1 = (z + zs - 1) >> 4;
        let mut p = 0usize;
        let y0 = y.max(0);
        let y1 = (y + ys).min(128);
        for i in xc0..=xc1 {
            let x0 = (x - i * 16).max(0);
            let x1 = (x + xs - i * 16).min(16);
            for j in zc0..=zc1 {
                let z0 = (z - j * 16).max(0);
                let z1 = (z + zs - j * 16).min(16);
                p = match self.chunks.get_mut(i, j) {
                    Some(chunk) => chunk.set_blocks_and_data(data, x0, y0, z0, x1, y1, z1, p),
                    None => p + empty_level_chunk::set_blocks_and_data_len(x0, y0, z0, x1, y1, z1) as usize,
                };
                self.set_tiles_dirty(i * 16 + x0, y0, j * 16 + z0, i * 16 + x1, y1, j * 16 + z1);
            }
        }
    }
}

/// `Tile.ownEmission(id)`: a block's light from its own place; none for faced-light blocks.
fn own_emission_of(id: i32) -> i32 {
    let r = blocks();
    if r.faced_light[id as usize] { 0 } else { r.light_emission[id as usize] }
}

/// What `Dimension.isValidSpawn` asks of the level.
impl SpawnLevel for Level {
    fn get_top_tile(&mut self, x: i32, z: i32) -> i32 {
        Level::get_top_tile(self, x, z)
    }

    fn is_solid(&self, id: i32) -> bool {
        blocks().solid[id as usize]
    }

    fn blocks_motion(&self, id: i32) -> bool {
        blocks().get(id).is_some_and(|block| block.material().blocks_motion())
    }
}

impl LevelSource for Level {
    fn get_tile(&self, x: i32, y: i32, z: i32) -> i32 {
        Level::get_tile(self, x, y, z)
    }

    /// The block entity there, if it is placed and not removed. Unlike `Level.getTileEntity`, it neither makes a
    /// missing one nor drops a removed one ([`Level::get_tile_entity_mut`] does).
    fn get_tile_entity(&self, x: i32, y: i32, z: i32) -> Option<&dyn BlockEntity> {
        self.get_chunk(x >> 4, z >> 4)?.get_block_entity(x & 15, y, z & 15)
    }

    fn get_brightness_min(&self, x: i32, y: i32, z: i32, min: i32) -> f32 {
        let br = self.get_raw_brightness(x, y, z).max(min);
        self.dimension.brightness_ramp[br as usize]
    }

    fn get_brightness(&self, x: i32, y: i32, z: i32) -> f32 {
        self.dimension.brightness_ramp[self.get_raw_brightness(x, y, z) as usize]
    }

    fn get_light_color(&self, x: i32, y: i32, z: i32, min_block: i32) -> i32 {
        let (sky, block);
        if !in_world(x, z) {
            sky = 15;
            block = 15;
        } else if light_color::takes_neighbour_light(Level::get_tile(self, x, y, z)) {
            let around = |layer| {
                let a = self.get_render_light(layer, x, y + 1, z).max(self.get_render_light(layer, x + 1, y, z));
                let b = self.get_render_light(layer, x - 1, y, z).max(self.get_render_light(layer, x, y, z + 1));
                a.max(b).max(self.get_render_light(layer, x, y, z - 1))
            };
            sky = around(LightLayer::Sky);
            block = around(LightLayer::Block);
        } else {
            sky = self.get_render_light(LightLayer::Sky, x, y, z);
            block = self.get_render_light(LightLayer::Block, x, y, z);
        }
        light_color::pack(sky, block.max(min_block))
    }

    fn get_data(&self, x: i32, y: i32, z: i32) -> i32 {
        Level::get_data(self, x, y, z)
    }

    /// `LevelSource.getGrassColor`: the grass colour map at the column's climate.
    fn get_grass_color(&self, x: i32, z: i32) -> i32 {
        let s = self.get_biome_source().sample(x, z);
        crate::level::colormap::GRASS.get(s.temperature, s.downfall)
    }

    /// `LevelSource.getFoliageColor`: the foliage colour map at the column's climate.
    fn get_foliage_color(&self, x: i32, z: i32) -> i32 {
        let s = self.get_biome_source().sample(x, z);
        crate::level::colormap::FOLIAGE.get(s.temperature, s.downfall)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block_entity::BlockEntityBase;
    use crate::entity::EntityBase;
    use crate::ids::block::CHEST;
    use std::any::Any;
    use std::sync::{Arc, Mutex};

    type Log = Arc<Mutex<Vec<&'static str>>>;

    /// 5 x 5 chunks of air round the origin, so entities within 32 blocks of it tick.
    fn level() -> Level {
        let mut level = Level::new(LevelInfo::new(1, "test"), DimensionKind::Normal);
        for cx in -2..=2 {
            for cz in -2..=2 {
                level.insert_chunk(Box::new(LevelChunk::new(cx, cz)));
            }
        }
        level
    }

    /// A block entity that logs its ticks and can remove its own block while ticking.
    struct Probe {
        base: BlockEntityBase,
        name: &'static str,
        log: Log,
        remove_block: bool,
    }

    fn probe(name: &'static str, log: &Log, remove_block: bool) -> Box<dyn BlockEntity> {
        Box::new(Probe { base: BlockEntityBase::default(), name, log: log.clone(), remove_block })
    }

    impl BlockEntity for Probe {
        fn base(&self) -> &BlockEntityBase {
            &self.base
        }

        fn base_mut(&mut self) -> &mut BlockEntityBase {
            &mut self.base
        }

        fn save_id(&self) -> &'static str {
            "Chest"
        }

        fn as_any(&self) -> &dyn Any {
            self
        }

        fn as_any_mut(&mut self) -> &mut dyn Any {
            self
        }

        fn tick(&mut self, level: &mut Level) {
            self.log.lock().unwrap().push(self.name);
            if self.remove_block {
                level.set_tile(self.base.x, self.base.y, self.base.z, 0);
            }
        }
    }

    #[test]
    fn displaced_block_entities_keep_ticking_as_java_objects_did() {
        let log = Log::default();
        let mut level = level();
        level.set_tile(1, 64, 1, CHEST);
        level.set_tile_entity(1, 64, 1, probe("a", &log, false));
        level.set_tile_entity(1, 64, 1, probe("b", &log, false));
        assert_eq!(level.tile_entity_list.len(), 3);
        level.tick_entities();
        assert_eq!(*log.lock().unwrap(), ["a", "b"]);

        // Removing takes the placed one ("b") off the list; "a", displaced but still listed, ticks on.
        level.remove_tile_entity(1, 64, 1);
        log.lock().unwrap().clear();
        level.tick_entities();
        assert_eq!(*log.lock().unwrap(), ["a"]);
        assert_eq!(level.tile_entity_list.len(), 2);
    }

    #[test]
    fn a_block_entity_that_removes_its_block_while_ticking_goes() {
        let log = Log::default();
        let mut level = level();
        level.set_tile(1, 64, 1, CHEST);
        level.set_tile_entity(1, 64, 1, probe("c", &log, true));
        level.tick_entities();
        assert_eq!(*log.lock().unwrap(), ["c"]);
        assert_eq!(level.get_tile(1, 64, 1), 0);
        assert!(level.get_chunk(0, 0).unwrap().get_block_entity(1, 64, 1).is_none());
        // The placeholder the chest made first was displaced while listed: it stays, as in Java.
        assert_eq!(level.tile_entity_list.len(), 1);
        log.lock().unwrap().clear();
        level.tick_entities();
        assert!(log.lock().unwrap().is_empty());
    }

    #[test]
    fn block_entities_set_while_ticking_wait_until_the_tick_is_done() {
        struct Spawner(BlockEntityBase, Log);
        impl BlockEntity for Spawner {
            fn base(&self) -> &BlockEntityBase {
                &self.0
            }
            fn base_mut(&mut self) -> &mut BlockEntityBase {
                &mut self.0
            }
            fn save_id(&self) -> &'static str {
                "Chest"
            }
            fn as_any(&self) -> &dyn Any {
                self
            }
            fn as_any_mut(&mut self) -> &mut dyn Any {
                self
            }
            fn tick(&mut self, level: &mut Level) {
                self.1.lock().unwrap().push("spawner");
                level.set_tile_and_data_raw(2, 64, 1, CHEST, 0);
                level.set_tile_entity(2, 64, 1, probe("new", &self.1, false));
            }
        }
        let log = Log::default();
        let mut level = level();
        level.set_tile(1, 64, 1, CHEST);
        level.set_tile_entity(1, 64, 1, Box::new(Spawner(BlockEntityBase::default(), log.clone())));
        level.tick_entities();
        assert_eq!(*log.lock().unwrap(), ["spawner"]);
        assert!(level.get_chunk(0, 0).unwrap().get_block_entity(2, 64, 1).is_some());
    }

    /// An entity that logs its ticks, walks along x and can remove itself.
    struct Walker {
        base: EntityBase,
        name: &'static str,
        log: Log,
        dx: f64,
        remove: bool,
    }

    impl std::ops::Deref for Walker {
        type Target = EntityBase;

        fn deref(&self) -> &EntityBase {
            &self.base
        }
    }

    impl std::ops::DerefMut for Walker {
        fn deref_mut(&mut self) -> &mut EntityBase {
            &mut self.base
        }
    }

    impl Entity for Walker {
        crate::entity_common!(crate::entity::EntityKind::Other);

        fn tick(&mut self, level: &mut Level) {
            // Out of the arena while it ticks.
            assert!(level.entities.get(self.base.id).is_none());
            self.log.lock().unwrap().push(self.name);
            self.base.x += self.dx;
            if self.remove {
                self.base.removed = true;
            }
        }
    }

    fn walker(id: i32, name: &'static str, log: &Log, x: f64, dx: f64, remove: bool) -> Box<dyn Entity> {
        let mut base = EntityBase::new(EntityId(id));
        base.x = x;
        base.y = 70.0;
        base.z = 8.0;
        Box::new(Walker { base, name, log: log.clone(), dx, remove })
    }

    #[test]
    fn entities_tick_in_order_out_of_the_arena_and_move_between_chunks() {
        let log = Log::default();
        let mut level = level();
        assert!(level.add_entity(walker(1, "one", &log, 15.5, 1.0, false)));
        assert!(level.add_entity(walker(2, "two", &log, 4.0, 0.0, true)));
        assert!(level.add_entity(walker(3, "three", &log, 6.0, 0.0, false)));
        assert!(!level.add_entity(walker(4, "far", &log, 500.0, 0.0, false)), "its chunk is not loaded");
        assert!(level.get_chunk(0, 0).unwrap().entity_blocks[4].contains(&EntityId(1)));

        level.tick_entities();
        assert_eq!(*log.lock().unwrap(), ["one", "two", "three"]);
        assert_eq!(level.entities.order, [EntityId(1), EntityId(3)]);
        assert!(level.entities.get(EntityId(2)).is_some_and(|e| e.base().removed), "buried: found, removed");
        assert!(level.entities.get_mut(EntityId(2)).is_none(), "not in the level");
        let (old, new) = (level.get_chunk(0, 0).unwrap(), level.get_chunk(1, 0).unwrap());
        assert!(!old.entity_blocks[4].contains(&EntityId(1)) && new.entity_blocks[4].contains(&EntityId(1)));
        assert!(!old.entity_blocks[4].contains(&EntityId(2)));
    }
}
