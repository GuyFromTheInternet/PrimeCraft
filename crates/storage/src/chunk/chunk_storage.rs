//! Where a level's chunks are kept, as the chunk cache sees it (Java: `world.level.chunk.storage.ChunkStorage`).
//!
//! Reading and writing go through the world's IO thread ([`crate::io_thread`]). A chunk is read and decoded there
//! ([`ChunkData`]) and finished on the tick thread with [`finish_load`], which puts its entities into the level's
//! arena; [`ChunkStorage::load`] does both and waits. To save, the tick thread takes a [`ChunkSnapshot`] (the
//! sections, and the entities' and block entities' NBT) and the IO thread encodes, deflates and writes it.
//!
//! The chunk cache (WP11) keeps what Java's did: it sets `last_save_time` to the level's tick time after a load and
//! before a save, clears `unsaved` after a save, and decides when to save with `LevelChunk::should_save`.

use super::old_chunk_storage::{ChunkData, ChunkSnapshot, finish_load};
use crate::error::StorageError;
use crossbeam_channel::{Receiver, Sender, unbounded};
use pc_world::chunk::LevelChunk;
use pc_world::level::Level;

/// A chunk read in the background: where it is, and what came of reading it.
pub struct LoadedChunk {
    pub x: i32,
    pub z: i32,
    /// The decoded chunk, `None` if none is stored there, or the error that stopped it.
    pub result: Result<Option<ChunkData>, StorageError>,
}

/// `ChunkStorage`.
pub trait ChunkStorage: Send {
    /// Reads and decodes the chunk stored at `x, z`, waiting for the IO thread. `Ok(None)` where Java's `load`
    /// returned null.
    fn read(&mut self, x: i32, z: i32) -> Result<Option<ChunkData>, StorageError>;

    /// Asks for the chunk at `x, z` to be read in the background. [`ChunkStorage::take_loaded`] hands it over.
    fn request_load(&mut self, x: i32, z: i32);

    /// The chunks read in the background since the last call, in the order they were asked for. Finish each with
    /// [`finish_load`] on the tick thread.
    fn take_loaded(&mut self) -> Vec<LoadedChunk>;

    /// `checkSession` as the storage last found it: an error once another game has taken the save.
    fn conflict(&self) -> Result<(), StorageError>;

    /// Writes a snapshot taken by [`ChunkSnapshot::capture`], in the background.
    fn save_snapshot(&mut self, snapshot: ChunkSnapshot) -> Result<(), StorageError>;

    /// `load(level, x, z)`: the chunk stored at `x, z` with its entities added to the level's arena and listed in it,
    /// or `None`. An error is one b1.7.3 threw out of `load`: the chunk cache logs it and makes a new chunk (on the
    /// client, an empty one).
    fn load(&mut self, level: &mut Level, x: i32, z: i32) -> Result<Option<Box<LevelChunk>>, StorageError> {
        Ok(self.read(x, z)?.map(|data| finish_load(level, data)))
    }

    /// `save(level, chunk)`: checks the session, takes the chunk's snapshot (which sets `last_save_had_entities`) and
    /// writes it in the background. The only error is a session conflict, which Java threw; write errors are logged.
    fn save(&mut self, level: &Level, chunk: &mut LevelChunk) -> Result<(), StorageError> {
        self.conflict()?;
        let snapshot = ChunkSnapshot::capture(level, chunk);
        chunk.last_save_had_entities = snapshot.had_entities;
        self.save_snapshot(snapshot)
    }

    /// `saveEntities(level, chunk)`: nothing, in both of b1.7.3's storages.
    fn save_entities(&mut self, level: &Level, chunk: &mut LevelChunk) {
        let _ = (level, chunk);
    }

    /// `tick()`: nothing, in both of b1.7.3's storages.
    fn tick(&mut self) {}

    /// `flush()`: waits until every chunk queued for writing is written. Java's did nothing, its writes being done
    /// already; the chunk cache calls it at the end of a forced save.
    fn flush(&mut self);
}

/// [`ChunkStorage::save`] for a chunk the level holds: the snapshot is taken in place. Returns false if the level does
/// not hold the chunk.
pub fn save_in_level(storage: &mut dyn ChunkStorage, level: &mut Level, x: i32, z: i32) -> Result<bool, StorageError> {
    storage.conflict()?;
    let Some(chunk) = level.get_chunk(x, z) else { return Ok(false) };
    let snapshot = ChunkSnapshot::capture(level, chunk);
    if let Some(chunk) = level.get_chunk_mut(x, z) {
        chunk.last_save_had_entities = snapshot.had_entities;
    }
    storage.save_snapshot(snapshot)?;
    Ok(true)
}

/// The channel background reads come back on.
pub(crate) struct LoadQueue {
    pub tx: Sender<LoadedChunk>,
    rx: Receiver<LoadedChunk>,
}

impl LoadQueue {
    pub fn new() -> Self {
        let (tx, rx) = unbounded();
        LoadQueue { tx, rx }
    }

    pub fn take(&self) -> Vec<LoadedChunk> {
        self.rx.try_iter().collect()
    }
}
