//! Chunks kept in McRegion region files, 32 × 32 chunks to a file (Java:
//! `world.level.chunk.storage.McRegionChunkStorage`).
//!
//! The chunk NBT is [`super::old_chunk_storage`]'s; the region files are WP01's [`crate::region`], opened and cached
//! by the IO thread. A chunk is written zlibbed, stamped with the current second, and the bytes the file grew by go
//! into the size on disk (`takeAddedBytes`), as in b1.7.3.

use super::chunk_storage::{ChunkStorage, LoadQueue, LoadedChunk};
use super::old_chunk_storage::{ChunkData, ChunkSnapshot, decode_chunk};
use crate::error::StorageError;
use crate::io_thread::{IoHandle, IoState};
use std::path::{Path, PathBuf};

/// `McRegionChunkStorage`: the chunks of one dimension, in `<base>/region`.
pub struct McRegionChunkStorage {
    base_dir: PathBuf,
    io: IoHandle,
    loads: LoadQueue,
}

impl McRegionChunkStorage {
    /// `new McRegionChunkStorage(baseDir)`, doing its IO through `io`.
    pub fn new(base_dir: impl Into<PathBuf>, io: IoHandle) -> Self {
        McRegionChunkStorage { base_dir: base_dir.into(), io, loads: LoadQueue::new() }
    }

    /// The folder holding `region/`.
    pub fn base_dir(&self) -> &Path {
        &self.base_dir
    }

    /// The read on the IO thread: `RegionFiles.getChunkInput`, `NbtIo.read`, then the chunk NBT. Java let the
    /// exceptions out of `load`; so does this, and logs them.
    fn read_on_io(state: &mut IoState, dir: &Path, x: i32, z: i32) -> Result<Option<ChunkData>, StorageError> {
        let result = (|| {
            let Some(raw) = state.regions.get_chunk_input(dir, x, z)? else { return Ok(None) };
            let (_, root) = raw.read_nbt()?;
            decode_chunk(&root, x, z)
        })();
        if let Err(e) = &result {
            tracing::error!("chunk {x},{z} in {}: {e}", dir.display());
        }
        result
    }

    /// The write on the IO thread: the NBT, zlibbed into the region file, and the growth added to the size on disk.
    /// Java caught and printed every exception here.
    fn write_on_io(state: &mut IoState, dir: &Path, snapshot: ChunkSnapshot) {
        if !state.may_write() {
            return;
        }
        let (x, z) = (snapshot.x, snapshot.z);
        let compressed = pc_nbt::io::zlib(&snapshot.to_nbt());
        let written =
            state.regions.write_chunk(dir, x, z, &compressed).and_then(|()| state.regions.take_added_bytes(dir, x, z));
        match written {
            Ok(added) => state.add_size(added as i64),
            Err(e) => tracing::error!("chunk {x},{z} in {}: {e}", dir.display()),
        }
    }
}

impl ChunkStorage for McRegionChunkStorage {
    fn read(&mut self, x: i32, z: i32) -> Result<Option<ChunkData>, StorageError> {
        let dir = self.base_dir.clone();
        self.io.call(move |state| Self::read_on_io(state, &dir, x, z))?
    }

    fn request_load(&mut self, x: i32, z: i32) {
        let (dir, tx) = (self.base_dir.clone(), self.loads.tx.clone());
        self.io.submit(move |state| {
            let _ = tx.send(LoadedChunk { x, z, result: Self::read_on_io(state, &dir, x, z) });
        });
    }

    fn take_loaded(&mut self) -> Vec<LoadedChunk> {
        self.loads.take()
    }

    fn conflict(&self) -> Result<(), StorageError> {
        self.io.conflict()
    }

    fn save_snapshot(&mut self, snapshot: ChunkSnapshot) -> Result<(), StorageError> {
        self.io.conflict()?;
        let dir = self.base_dir.clone();
        self.io.submit(move |state| Self::write_on_io(state, &dir, snapshot));
        Ok(())
    }

    fn flush(&mut self) {
        self.io.flush();
    }
}
