//! One open world's files (Java: `world.level.storage.LevelStorage`).
//!
//! A [`LevelStorage`] reads `level.dat`, checks `session.lock`, makes the chunk storage for each dimension, writes
//! `level.dat` back and names the files under `data/`. The file storages do their disk work on the world's IO thread
//! ([`crate::io_thread`]); dropping the storage, and every chunk storage made from it, finishes the queued work.

use crate::chunk::ChunkStorage;
use crate::error::StorageError;
use crate::io_thread::IoHandle;
use crate::level_data::LevelData;
use crate::player_io::PlayerIo;
use pc_nbt::CompoundTag;
use pc_world::dimension::DimensionKind;
use std::path::PathBuf;

/// `LevelStorage`.
pub trait LevelStorage: Send {
    /// `prepareLevel()`: the world's `LevelData` from `level.dat`, or `level.dat_old` if that fails; `None` for a new
    /// world.
    fn prepare_level(&mut self) -> Option<LevelData>;

    /// `checkSession()`: an error if another game has opened the world since this one did.
    fn check_session(&self) -> Result<(), StorageError>;

    /// `createChunkStorage(dimension)`: the Nether's chunks live in `DIM-1`, every other dimension's in the world's
    /// folder.
    fn create_chunk_storage(&mut self, dimension: &DimensionKind) -> Option<Box<dyn ChunkStorage>>;

    /// `saveLevelData(levelData, players)`: writes `level.dat` with the first player's tag (`saveWithoutId`, which
    /// the caller makes), or none. Folds the chunk bytes written so far into `data`'s size on disk.
    fn save_level_data_with_players(&mut self, data: &mut LevelData, first_player: Option<CompoundTag>);

    /// `saveLevelData(levelData)`: writes `level.dat` with the player tag `data` was loaded with.
    fn save_level_data(&mut self, data: &mut LevelData);

    /// `getDataFile(id)`: `data/<id>.dat`, or `None` for a storage without files.
    fn get_data_file(&self, id: &str) -> Option<PathBuf>;

    /// The files under `data/`, for a `SavedDataStorage`; `None` for a storage without files.
    fn data_files(&self) -> Option<DataFiles>;

    /// `getPlayerIO()` (the server's): the player files.
    fn player_io(&self) -> Option<PlayerIo> {
        None
    }

    /// `closeAll()` (the server's): closes the open region files.
    fn close_all(&mut self) {}

    /// Waits until every queued write is done.
    fn flush(&mut self) {}
}

/// The files under a world's `data/` folder, read and written on its IO thread.
#[derive(Clone, Debug)]
pub struct DataFiles {
    dir: PathBuf,
    io: IoHandle,
}

impl DataFiles {
    pub(crate) fn new(dir: PathBuf, io: IoHandle) -> Self {
        DataFiles { dir, io }
    }

    /// `getDataFile(id)`.
    pub fn path(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.dat"))
    }

    /// The file's bytes after every write queued before, or `None` if it does not exist.
    pub fn read(&self, id: &str) -> Result<Option<Vec<u8>>, StorageError> {
        let path = self.path(id);
        self.io
            .call(move |_| if path.exists() { std::fs::read(&path).map(Some) } else { Ok(None) })?
            .map_err(Into::into)
    }

    /// Writes the file in the background (a `FileOutputStream`: made or emptied, then written). Errors are logged.
    pub fn write(&self, id: &str, bytes: Vec<u8>) {
        let path = self.path(id);
        self.io.submit(move |_| {
            if let Err(e) = std::fs::write(&path, bytes) {
                tracing::error!("{}: {e}", path.display());
            }
        });
    }

    /// Waits until every queued write is done.
    pub fn flush(&self) {
        self.io.flush();
    }
}
