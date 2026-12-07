//! A world in a folder with its chunks in McRegion region files (Java: `world.level.storage.McRegionLevelStorage`,
//! the client's and the server's).

use crate::chunk::{ChunkStorage, McRegionChunkStorage};
use crate::error::StorageError;
use crate::file_level_storage::FileLevelStorage;
use crate::io_thread::{IoHandle, IoMode};
use crate::level_data::LevelData;
use crate::level_storage::{DataFiles, LevelStorage};
use crate::player_io::PlayerIo;
use pc_nbt::CompoundTag;
use pc_world::dimension::DimensionKind;
use std::path::{Path, PathBuf};

/// The storage version `level.dat` holds for a McRegion world.
pub const MCREGION_VERSION: i32 = 19132;

/// `McRegionLevelStorage`: a [`FileLevelStorage`] whose chunks are in `region/` (the Nether's in `DIM-1/region/`).
pub struct McRegionLevelStorage {
    inner: FileLevelStorage,
}

impl McRegionLevelStorage {
    /// `new McRegionLevelStorage(workDir, levelId, createPlayerDir)`, with an IO thread.
    pub fn new(work_dir: &Path, level_id: &str, create_player_dir: bool) -> Result<Self, StorageError> {
        Self::with_mode(work_dir, level_id, create_player_dir, IoMode::Thread)
    }

    /// As [`McRegionLevelStorage::new`], with the IO run as `mode` says.
    pub fn with_mode(
        work_dir: &Path,
        level_id: &str,
        create_player_dir: bool,
        mode: IoMode,
    ) -> Result<Self, StorageError> {
        Ok(McRegionLevelStorage { inner: FileLevelStorage::with_mode(work_dir, level_id, create_player_dir, mode)? })
    }

    /// The world's folder.
    pub fn dir(&self) -> &Path {
        self.inner.dir()
    }

    /// The id this game wrote into `session.lock`.
    pub fn session_id(&self) -> i64 {
        self.inner.session_id()
    }

    /// The world's IO thread.
    pub fn io(&self) -> &IoHandle {
        self.inner.io()
    }

    /// `createChunkStorage(dimension)`, as the concrete type.
    pub fn chunk_storage(&self, dimension: &DimensionKind) -> McRegionChunkStorage {
        McRegionChunkStorage::new(self.inner.chunk_dir(dimension), self.inner.io().clone())
    }
}

impl LevelStorage for McRegionLevelStorage {
    fn prepare_level(&mut self) -> Option<LevelData> {
        self.inner.prepare()
    }

    fn check_session(&self) -> Result<(), StorageError> {
        self.inner.check()
    }

    fn create_chunk_storage(&mut self, dimension: &DimensionKind) -> Option<Box<dyn ChunkStorage>> {
        Some(Box::new(self.chunk_storage(dimension)))
    }

    /// Marks the data as McRegion's first. Only this form does: `saveLevelData(levelData)` writes the version the
    /// data holds.
    fn save_level_data_with_players(&mut self, data: &mut LevelData, first_player: Option<CompoundTag>) {
        data.set_storage_version(MCREGION_VERSION);
        self.inner.save_with_players(data, first_player);
    }

    fn save_level_data(&mut self, data: &mut LevelData) {
        self.inner.save_loaded(data);
    }

    fn get_data_file(&self, id: &str) -> Option<PathBuf> {
        Some(self.inner.data_dir().join(format!("{id}.dat")))
    }

    fn data_files(&self) -> Option<DataFiles> {
        self.inner.data_files()
    }

    fn player_io(&self) -> Option<PlayerIo> {
        Some(self.inner.players())
    }

    /// The server's `closeAll()`: `RegionFiles.closeAll()`, after what is queued.
    fn close_all(&mut self) {
        self.inner.io().close_regions();
    }

    fn flush(&mut self) {
        self.inner.io().flush();
    }
}
