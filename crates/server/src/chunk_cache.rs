//! A level's chunk cache (Java: PrimeCraft's single-player `ServerChunkCache`, b1.7.3's dedicated
//! `ServerLevelChunkCache`, and the `ChunkSource` half of `Level`): which chunks are in, in what order they came, how
//! new ones are read or made, and how they are saved and dropped.
//!
//! The chunks themselves live in the level ([`Level::chunks`]); the cache keeps the rest:
//! - **the order chunks came in** (Java's `chunks` list), which is the order they are saved in, 24 at a time;
//! - **the level source** ([`LevelGenerator`], WP09), which makes chunks and populates them by b1.7.3's rule;
//! - **the storage** the chunks are read from first and saved to;
//! - **the chunks waiting to be dropped** (dedicated server only).
//!
//! Two kinds, as in Java:
//! - [`CacheKind::Integrated`], PrimeCraft's single-player cache. It never drops a chunk (decision D5), relights a
//!   chunk's faced lights as it comes in, and a population that reads a missing chunk makes it
//!   ([`MissingChunks::Create`]).
//! - [`CacheKind::Dedicated`], b1.7.3's server cache. It drops chunks no player sees, unless they are near the spawn;
//!   it does not relight faced lights; a population that reads a missing chunk sees air ([`MissingChunks::Air`]).
//!
//! **Reading and making off the tick thread.** In exact runs every chunk is read or made on the tick thread when it is
//! asked for, as b1.7.3 did. Otherwise [`ServerChunkCache::request`] asks the storage's IO thread for it, and if there
//! is none stored, makes its terrain on a worker. The chunks come in on the tick thread ([`ServerChunkCache::pump`])
//! in the order they were asked for, each then populated by b1.7.3's rule, so population still runs in request order.
//! A chunk asked for at once ([`ServerChunkCache::create`]) while it is on its way is read or made there and then, and
//! the late copy is dropped.

use crate::java_hash_set::JavaHashSet;
use crossbeam_channel::{Receiver, Sender, unbounded};
use parking_lot::Mutex;
use pc_core::JavaRandom;
use pc_core::pos::ChunkPos;
use pc_storage::StorageError;
use pc_storage::chunk::{ChunkData, ChunkStorage, finish_load, save_in_level};
use pc_world::chunk::LevelChunk;
use pc_world::dimension::{DimensionKind, SpawnLevel};
use pc_world::level::Level;
use pc_worldgen::population::{LevelGenerator, MissingChunks};
use pc_worldgen::{ChunkGenerator, TerrainScratch, new_chunk_blocks};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

/// Which of b1.7.3's chunk caches this is. See the module docs.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CacheKind {
    /// PrimeCraft's single-player `ServerChunkCache`, in the integrated server.
    Integrated,
    /// b1.7.3's `ServerLevelChunkCache`, in the dedicated server.
    Dedicated,
}

/// What the level source's loader shares with the cache: the storage, and the chunks made since the cache last
/// looked, in the order they were made (population can make chunks inside another chunk's making).
struct Shared {
    storage: Option<Box<dyn ChunkStorage>>,
    made: Vec<ChunkPos>,
    /// Errors b1.7.3 printed and went on from.
    errors: Vec<StorageError>,
}

/// A chunk on its way in.
enum Slot {
    /// Asked of the storage's IO thread.
    Reading,
    /// Its terrain is being made on a worker.
    Making,
    /// Read, to be finished on the tick thread.
    Read(ChunkData),
    /// Made, with the state the level source's random was left in.
    Made(Box<LevelChunk>, JavaRandom),
}

/// The background half of the cache: chunks asked for and not yet in.
struct Pipeline {
    /// The order they were asked for, which is the order they come in.
    queue: VecDeque<ChunkPos>,
    slots: HashMap<ChunkPos, Slot>,
    made_tx: Sender<(ChunkPos, Box<LevelChunk>, JavaRandom)>,
    made_rx: Receiver<(ChunkPos, Box<LevelChunk>, JavaRandom)>,
}

thread_local! {
    /// Each worker's terrain buffers, kept between chunks.
    static SCRATCH: RefCell<TerrainScratch> = RefCell::new(TerrainScratch::new());
}

/// See the module docs.
pub struct ServerChunkCache {
    generator: LevelGenerator,
    shared: Arc<Mutex<Shared>>,
    kind: CacheKind,
    /// Java's `chunks` list: the chunks in the order they came in.
    chunks: Vec<ChunkPos>,
    /// `chunksToUnload`, dedicated only. Its order decides which 100 go first; see [`ServerChunkCache::tick`].
    to_unload: JavaHashSet<UnloadKey>,
    /// `createMissing`: reads of missing chunks make them (dedicated; set while a player changes dimension).
    pub create_missing: bool,
    /// `savingOff`: the console's `save-off` (dedicated).
    pub saving_off: bool,
    pipeline: Option<Pipeline>,
    /// The Nether's level source makes no heightmap.
    hell: bool,
    /// The flat source leaves the random alone.
    flat: bool,
}

/// A key of `chunksToUnload`: b1.7.3 kept `Integer`s of `ChunkPos.hashCode`, whose hash is themselves.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
struct UnloadKey(ChunkPos);

impl crate::java_hash_set::JavaHash for UnloadKey {
    fn java_hash_code(&self) -> i32 {
        ChunkPos::java_hash(self.0.x, self.0.z)
    }
}

impl ServerChunkCache {
    /// A cache over `storage` (none for a level kept only in memory), making chunks with `generator`. `background`
    /// reads and makes chunks off the tick thread; exact runs pass false.
    pub fn new(
        mut generator: LevelGenerator,
        storage: Option<Box<dyn ChunkStorage>>,
        kind: CacheKind,
        background: bool,
    ) -> Self {
        let shared = Arc::new(Mutex::new(Shared { storage, made: Vec::new(), errors: Vec::new() }));
        generator.missing_chunks = match kind {
            CacheKind::Integrated => MissingChunks::Create,
            CacheKind::Dedicated => MissingChunks::Air,
        };
        // Every chunk the level source makes asks this first: so the cache hears of each, in order, even those made
        // inside a population, and reads it from storage if it is there (`ServerChunkCache.create`'s `load`).
        let loader = Arc::clone(&shared);
        generator.load = Some(Box::new(move |level: &mut Level, x, z| {
            let mut shared = loader.lock();
            shared.made.push(ChunkPos::new(x, z));
            load_from(&mut shared, level, x, z)
        }));
        let hell = matches!(**generator.terrain(), ChunkGenerator::Hell(_));
        let flat = matches!(**generator.terrain(), ChunkGenerator::Flat(_));
        let pipeline = background.then(|| {
            let (made_tx, made_rx) = unbounded();
            Pipeline { queue: VecDeque::new(), slots: HashMap::new(), made_tx, made_rx }
        });
        ServerChunkCache {
            generator,
            shared,
            kind,
            chunks: Vec::new(),
            to_unload: JavaHashSet::new(),
            create_missing: false,
            saving_off: false,
            pipeline,
            hell,
            flat,
        }
    }

    pub fn kind(&self) -> CacheKind {
        self.kind
    }

    /// The level source, for the Konsent's sites (WP21) and the sapling hook's terrain.
    pub fn generator_mut(&mut self) -> &mut LevelGenerator {
        &mut self.generator
    }

    /// The chunks in the order they came in.
    pub fn chunk_order(&self) -> &[ChunkPos] {
        &self.chunks
    }

    /// How many chunks are on their way in.
    pub fn in_flight(&self) -> usize {
        self.pipeline.as_ref().map_or(0, |p| p.slots.len())
    }

    /// Whether chunks are read and made off the tick thread.
    pub fn is_background(&self) -> bool {
        self.pipeline.is_some()
    }

    /// The storage errors b1.7.3 printed and went on from, since the last call.
    pub fn take_errors(&mut self) -> Vec<StorageError> {
        std::mem::take(&mut self.shared.lock().errors)
    }

    /// `create(x, z)`: the chunk, read or made now if it is not in. A chunk on its way in is read or made again here.
    pub fn create(&mut self, level: &mut Level, x: i32, z: i32) {
        let pos = ChunkPos::new(x, z);
        self.to_unload.remove(&UnloadKey(pos));
        if level.has_chunk(x, z) {
            return;
        }
        if let Some(pipeline) = &mut self.pipeline {
            pipeline.slots.remove(&pos);
        }
        match self.kind {
            CacheKind::Integrated => self.generator.create_chunk(level, x, z),
            CacheKind::Dedicated => {
                // b1.7.3's server cache: as the level source's, without relighting faced lights.
                let loaded = {
                    let mut shared = self.shared.lock();
                    shared.made.push(pos);
                    load_from(&mut shared, level, x, z)
                };
                let chunk = match loaded {
                    Some(chunk) => chunk,
                    None => self.generator.make_chunk(level, x, z),
                };
                self.put_in(level, chunk);
            }
        }
        self.note_made();
    }

    /// Asks for the chunk to come in, in the background where the cache works so, or else now ([`Self::create`]).
    /// It comes in at a later [`Self::pump`], after every chunk asked for before it.
    pub fn request(&mut self, level: &mut Level, x: i32, z: i32) {
        let pos = ChunkPos::new(x, z);
        self.to_unload.remove(&UnloadKey(pos));
        let Some(pipeline) = &mut self.pipeline else {
            self.create(level, x, z);
            return;
        };
        if level.has_chunk(x, z) || pipeline.slots.contains_key(&pos) {
            return;
        }
        let mut shared = self.shared.lock();
        match &mut shared.storage {
            Some(storage) => {
                storage.request_load(x, z);
                pipeline.slots.insert(pos, Slot::Reading);
            }
            None => {
                drop(shared);
                Self::start_making(pipeline, self.generator.terrain(), pos);
            }
        }
        pipeline.queue.push_back(pos);
    }

    /// Forgets a chunk asked for and not yet in.
    pub fn cancel(&mut self, x: i32, z: i32) {
        if let Some(pipeline) = &mut self.pipeline {
            pipeline.slots.remove(&ChunkPos::new(x, z));
        }
    }

    fn start_making(pipeline: &mut Pipeline, terrain: &Arc<ChunkGenerator>, pos: ChunkPos) {
        pipeline.slots.insert(pos, Slot::Making);
        let terrain = Arc::clone(terrain);
        let tx = pipeline.made_tx.clone();
        rayon::spawn(move || {
            let mut blocks = new_chunk_blocks();
            let mut random = JavaRandom::new(0);
            SCRATCH.with(|scratch| {
                terrain.get_chunk_with(&mut scratch.borrow_mut(), &mut random, pos.x, pos.z, &mut blocks);
            });
            let chunk = Box::new(LevelChunk::from_blocks(pos.x, pos.z, &blocks[..]));
            let _ = tx.send((pos, chunk, random));
        });
    }

    /// Takes in what the background has finished, in the order it was asked for: a chunk waits for those asked for
    /// before it. Returns how many came in.
    pub fn pump(&mut self, level: &mut Level) -> usize {
        self.pump_until(level, None, &mut |_| {})
    }

    /// [`Self::pump`], waiting until every chunk asked for is in (the start, and a player's first area).
    pub fn pump_all(&mut self, level: &mut Level) -> usize {
        self.pump_all_with(level, &mut |_| {})
    }

    /// [`Self::pump_all`], with `after_each` run after each chunk comes in (the start area lights each chunk before
    /// the next comes, as b1.7.3 did).
    pub fn pump_all_with(&mut self, level: &mut Level, after_each: &mut dyn FnMut(&mut Level)) -> usize {
        let mut count = 0;
        while self.pipeline.as_ref().is_some_and(|p| !p.queue.is_empty()) {
            count += self.pump_until(level, Some(std::time::Duration::from_millis(2)), after_each);
        }
        count
    }

    fn pump_until(
        &mut self,
        level: &mut Level,
        wait: Option<std::time::Duration>,
        after_each: &mut dyn FnMut(&mut Level),
    ) -> usize {
        let Some(pipeline) = &mut self.pipeline else { return 0 };
        // What the storage read.
        let loaded = self.shared.lock().storage.as_mut().map(|s| s.take_loaded()).unwrap_or_default();
        for chunk in loaded {
            let pos = ChunkPos::new(chunk.x, chunk.z);
            if !matches!(pipeline.slots.get(&pos), Some(Slot::Reading)) {
                continue;
            }
            match chunk.result {
                Ok(Some(data)) => {
                    pipeline.slots.insert(pos, Slot::Read(data));
                }
                Ok(None) => Self::start_making(pipeline, self.generator.terrain(), pos),
                Err(e) => {
                    tracing::error!("Couldn't read chunk {}, {}: {e}", pos.x, pos.z);
                    self.shared.lock().errors.push(e);
                    Self::start_making(pipeline, self.generator.terrain(), pos);
                }
            }
        }
        // What the workers made.
        let mut made: Vec<_> = pipeline.made_rx.try_iter().collect();
        if made.is_empty()
            && let Some(wait) = wait
            && pipeline
                .queue
                .front()
                .is_some_and(|p| matches!(pipeline.slots.get(p), Some(Slot::Making | Slot::Reading)))
            && let Ok(m) = pipeline.made_rx.recv_timeout(wait)
        {
            made.push(m);
        }
        for (pos, chunk, random) in made {
            if matches!(pipeline.slots.get(&pos), Some(Slot::Making)) {
                pipeline.slots.insert(pos, Slot::Made(chunk, random));
            }
        }
        // In, in order.
        let mut count = 0;
        loop {
            let Some(pipeline) = &mut self.pipeline else { break };
            let Some(&pos) = pipeline.queue.front() else { break };
            let ready = match pipeline.slots.get(&pos) {
                None => {
                    pipeline.queue.pop_front();
                    continue;
                }
                Some(Slot::Read(_) | Slot::Made(..)) => true,
                Some(_) => false,
            };
            if !ready {
                break;
            }
            pipeline.queue.pop_front();
            let slot = pipeline.slots.remove(&pos);
            if level.has_chunk(pos.x, pos.z) {
                continue;
            }
            let chunk = match slot {
                Some(Slot::Read(data)) => {
                    let mut chunk = finish_load(level, data);
                    chunk.last_save_time = level.get_tick_time();
                    chunk
                }
                Some(Slot::Made(mut chunk, random)) => {
                    if !self.hell {
                        level.recalc_heightmap_detached(&mut chunk);
                    }
                    if !self.flat {
                        *self.generator.random_mut() = random;
                    }
                    chunk
                }
                _ => unreachable!(),
            };
            self.shared.lock().made.push(pos);
            self.put_in(level, chunk);
            self.note_made();
            after_each(level);
            count += 1;
        }
        count
    }

    /// The rest of `create` for a chunk read or made: in it goes, its lava is lit (nothing), its faced lights are
    /// relit (single-player only), its block entities and entities join the level, and it and its neighbours are
    /// populated where b1.7.3's rule says.
    fn put_in(&mut self, level: &mut Level, chunk: Box<LevelChunk>) {
        let (x, z) = (chunk.x, chunk.z);
        level.insert_chunk(chunk);
        if let Some(chunk) = level.get_chunk_mut(x, z) {
            chunk.light_lava();
        }
        if self.kind == CacheKind::Integrated {
            level.relight_faced_lights(x, z);
        }
        level.load_chunk(x, z);
        self.generator.populate_around(level, x, z);
    }

    /// Moves the chunks made since the last look into the cache's list, in the order they were made.
    fn note_made(&mut self) {
        let made = std::mem::take(&mut self.shared.lock().made);
        self.chunks.extend(made);
    }

    /// `unloadLater(x, z)`: the dedicated server drops a chunk no player sees, unless its middle is within 128 blocks
    /// of the spawn on both axes. A chunk still on its way in is forgotten instead.
    pub fn unload_later(&mut self, level: &Level, x: i32, z: i32) {
        if self.kind != CacheKind::Dedicated {
            return;
        }
        let spawn = level.get_shared_spawn_pos();
        let xd = x * 16 + 8 - spawn.x;
        let zd = z * 16 + 8 - spawn.z;
        let r = 128;
        if xd < -r || xd > r || zd < -r || zd > r {
            if level.has_chunk(x, z) {
                self.to_unload.insert(UnloadKey(ChunkPos::new(x, z)));
            } else {
                self.cancel(x, z);
            }
        }
    }

    /// `tick()`: the dedicated server drops up to 100 chunks, each saved first; then the storage ticks.
    pub fn tick(&mut self, level: &mut Level) -> Result<(), StorageError> {
        if self.saving_off {
            return Ok(());
        }
        for _ in 0..100 {
            let Some(key) = self.to_unload.iter().next() else { break };
            let ChunkPos { x, z } = key.0;
            level.unload_chunk(x, z);
            self.save_chunk(level, x, z)?;
            self.to_unload.remove(&key);
            level.remove_chunk(x, z);
            if let Some(i) = self.chunks.iter().position(|&p| p == key.0) {
                self.chunks.remove(i);
            }
        }
        if let Some(storage) = &mut self.shared.lock().storage {
            storage.tick();
        }
        Ok(())
    }

    fn save_chunk(&mut self, level: &mut Level, x: i32, z: i32) -> Result<(), StorageError> {
        let tick_time = level.get_tick_time();
        let mut shared = self.shared.lock();
        let Some(storage) = &mut shared.storage else { return Ok(()) };
        if let Some(chunk) = level.get_chunk_mut(x, z) {
            chunk.last_save_time = tick_time;
        }
        save_in_level(storage.as_mut(), level, x, z)?;
        Ok(())
    }

    /// `save(force)`: saves the chunks that want it, in the order they came in, at most 24 unless forced (then false
    /// if more wait). A forced save waits for the writes. A session another game took stops it with an error, as
    /// Java's `LevelConflictException` did.
    pub fn save(&mut self, level: &mut Level, force: bool) -> Result<bool, StorageError> {
        if self.saving_off {
            return Ok(true);
        }
        let mut saves = 0;
        let tick_time = level.get_tick_time();
        for i in 0..self.chunks.len() {
            let ChunkPos { x, z } = self.chunks[i];
            let Some(chunk) = level.get_chunk(x, z) else { continue };
            // saveEntities does nothing in either storage.
            if chunk.should_save(force, tick_time) {
                self.save_chunk(level, x, z)?;
                if let Some(chunk) = level.get_chunk_mut(x, z) {
                    chunk.unsaved = false;
                }
                saves += 1;
                if saves == 24 && !force {
                    return Ok(false);
                }
            }
        }
        if force && let Some(storage) = &mut self.shared.lock().storage {
            storage.flush();
        }
        Ok(true)
    }

    /// Waits for every write queued.
    pub fn flush(&mut self) {
        if let Some(storage) = &mut self.shared.lock().storage {
            storage.flush();
        }
    }

    /// The chunks waiting to be dropped.
    pub fn unload_pending(&self) -> usize {
        self.to_unload.len()
    }

    /// `gatherStats`.
    pub fn gather_stats(&self, level: &Level) -> String {
        format!("ServerChunkCache: {} Drop: {}", level.chunks().len(), self.to_unload.len())
    }
}

/// `ServerChunkCache.load`: the stored chunk with its entities in the level's arena, its last save the level's tick
/// time. A storage error is logged and a new chunk is made, as b1.7.3 printed it and went on.
fn load_from(shared: &mut Shared, level: &mut Level, x: i32, z: i32) -> Option<Box<LevelChunk>> {
    let storage = shared.storage.as_mut()?;
    match storage.load(level, x, z) {
        Ok(Some(mut chunk)) => {
            chunk.last_save_time = level.get_tick_time();
            Some(chunk)
        }
        Ok(None) => None,
        Err(e) => {
            tracing::error!("Couldn't read chunk {x}, {z}: {e}");
            shared.errors.push(e);
            None
        }
    }
}

/// A level and its cache seen as `Level` while it looks for the spawn (`isFindingSpawn`): a read of a missing chunk
/// makes it, as both of b1.7.3's caches did then.
pub struct FindingSpawn<'a> {
    pub level: &'a mut Level,
    pub cache: &'a mut ServerChunkCache,
}

impl SpawnLevel for FindingSpawn<'_> {
    fn get_top_tile(&mut self, x: i32, z: i32) -> i32 {
        get_top_tile(self.level, self.cache, x, z)
    }

    fn is_solid(&self, id: i32) -> bool {
        SpawnLevel::is_solid(&*self.level, id)
    }

    fn blocks_motion(&self, id: i32) -> bool {
        SpawnLevel::blocks_motion(&*self.level, id)
    }
}

/// `Level.getTopTile(x, z)` where the read makes the chunk.
pub fn get_top_tile(level: &mut Level, cache: &mut ServerChunkCache, x: i32, z: i32) -> i32 {
    ensure_at(level, cache, x, z);
    level.get_top_tile(x, z)
}

/// Makes the chunk holding block `(x, z)` if a read there would have made it: inside the world's ±32,000,000.
pub fn ensure_at(level: &mut Level, cache: &mut ServerChunkCache, x: i32, z: i32) {
    // b1.7.3's `getTile` bounds: z may be 32,000,000 itself.
    if (-32_000_000..32_000_000).contains(&x)
        && (-32_000_000..=32_000_000).contains(&z)
        && !level.has_chunk(x >> 4, z >> 4)
    {
        cache.create(level, x >> 4, z >> 4);
    }
}

/// Positions already asked for, so a list of them can be asked for once each.
pub fn dedup_in_order(positions: &[ChunkPos]) -> Vec<ChunkPos> {
    let mut seen = HashSet::new();
    positions.iter().copied().filter(|p| seen.insert(*p)).collect()
}

/// The dimension id b1.7.3 gave a kind of dimension: 0 the overworld, -1 the Nether, 1 the sky.
pub fn dimension_id(kind: &DimensionKind) -> i32 {
    match kind {
        DimensionKind::Hell => -1,
        DimensionKind::Sky => 1,
        DimensionKind::Normal | DimensionKind::Flat(_) => 0,
    }
}
