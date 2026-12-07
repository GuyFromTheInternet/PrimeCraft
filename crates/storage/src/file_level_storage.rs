//! A world in a folder (Java: `world.level.storage.FileLevelStorage`, the client's and the server's, which also
//! implements `PlayerIO`).
//!
//! Opening the world makes its folders, writes `session.lock` (the time, a big-endian long) and starts its IO thread.
//! `level.dat` is written as b1.7.3 wrote it: to `level.dat_new`, then the old `level.dat` becomes `level.dat_old`,
//! then the new one becomes `level.dat`. Chunks are in the Alpha format ([`OldChunkStorage`]); the McRegion storage
//! ([`crate::McRegionLevelStorage`]) is this with region files.

use crate::chunk::{ChunkStorage, OldChunkStorage};
use crate::error::StorageError;
use crate::io_thread::{IoHandle, IoMode, SessionLock};
use crate::level_data::{LevelData, now_millis};
use crate::level_storage::{DataFiles, LevelStorage};
use crate::player_io::PlayerIo;
use pc_nbt::CompoundTag;
use pc_world::dimension::DimensionKind;
use std::path::{Path, PathBuf};

/// Which player tag `level.dat` gets.
enum PlayerTag {
    /// `createTag()`: the one it was loaded with.
    Loaded,
    /// `createTag(players)`: the first player's, or none.
    First(Option<CompoundTag>),
}

/// `FileLevelStorage`.
pub struct FileLevelStorage {
    dir: PathBuf,
    players_dir: PathBuf,
    data_dir: PathBuf,
    session: SessionLock,
    io: IoHandle,
    /// The IO thread's added bytes already folded into the size on disk of the `LevelData` last saved.
    folded_bytes: i64,
}

impl FileLevelStorage {
    /// `new FileLevelStorage(workDir, levelId, createPlayerDir)`, with an IO thread.
    pub fn new(work_dir: &Path, level_id: &str, create_player_dir: bool) -> Result<Self, StorageError> {
        Self::with_mode(work_dir, level_id, create_player_dir, IoMode::Thread)
    }

    /// As [`FileLevelStorage::new`], with the IO run as `mode` says.
    pub fn with_mode(
        work_dir: &Path,
        level_id: &str,
        create_player_dir: bool,
        mode: IoMode,
    ) -> Result<Self, StorageError> {
        let session_id = now_millis();
        let dir = work_dir.join(level_id);
        // Java ignores what mkdirs returns; a folder that cannot be made shows up as a failed write.
        let _ = std::fs::create_dir_all(&dir);
        let players_dir = dir.join("players");
        let data_dir = dir.join("data");
        let _ = std::fs::create_dir_all(&data_dir);
        if create_player_dir {
            let _ = std::fs::create_dir_all(&players_dir);
        }
        let session = SessionLock { path: dir.join("session.lock"), id: session_id };
        std::fs::write(&session.path, session_id.to_be_bytes()).map_err(StorageError::SessionLock)?;
        let io = IoHandle::new(mode, Some(session.clone()));
        Ok(FileLevelStorage { dir, players_dir, data_dir, session, io, folded_bytes: 0 })
    }

    /// `getDir()`: the world's folder.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The id this game wrote into `session.lock`.
    pub fn session_id(&self) -> i64 {
        self.session.id
    }

    /// The world's IO thread.
    pub fn io(&self) -> &IoHandle {
        &self.io
    }

    /// Reads one `level.dat` file, logging what goes wrong as Java printed it.
    fn read_level_dat(path: &Path) -> Option<LevelData> {
        if !path.exists() {
            return None;
        }
        let read = std::fs::read(path).map_err(pc_nbt::NbtError::from).and_then(|b| LevelData::read_level_dat(&b));
        match read {
            Ok(data) => Some(data),
            Err(e) => {
                tracing::error!("{}: {e}", path.display());
                None
            }
        }
    }

    /// `prepareLevel()`, on the IO thread.
    pub(crate) fn prepare(&self) -> Option<LevelData> {
        let dir = self.dir.clone();
        let read = self.io.call(move |_| {
            Self::read_level_dat(&dir.join("level.dat")).or_else(|| Self::read_level_dat(&dir.join("level.dat_old")))
        });
        read.ok().flatten()
    }

    /// `checkSession()`, read now on this thread; a conflict the IO thread found first counts too.
    pub fn check(&self) -> Result<(), StorageError> {
        self.io.conflict()?;
        self.session.check()
    }

    /// The `level.dat` juggling, on the IO thread. Java's renames ignore failure, and so do these.
    fn write_level_dat(dir: &Path, bytes: &[u8]) -> std::io::Result<()> {
        let (new, old, file) = (dir.join("level.dat_new"), dir.join("level.dat_old"), dir.join("level.dat"));
        std::fs::write(&new, bytes)?;
        if old.exists() {
            let _ = std::fs::remove_file(&old);
        }
        let _ = std::fs::rename(&file, &old);
        if file.exists() {
            let _ = std::fs::remove_file(&file);
        }
        let _ = std::fs::rename(&new, &file);
        if new.exists() {
            let _ = std::fs::remove_file(&new);
        }
        Ok(())
    }

    /// `saveLevelData` either way. The size on disk the IO thread writes counts every chunk queued before; `data`
    /// gets what the thread had written so far, and the rest at the next save.
    fn save_data(&mut self, data: &mut LevelData, player: PlayerTag) {
        let added = self.io.added_bytes();
        data.set_size_on_disk(data.get_size_on_disk() + (added - self.folded_bytes));
        self.folded_bytes = added;
        let mut data = data.clone();
        let dir = self.dir.clone();
        self.io.submit(move |state| {
            // Level.saveLevelData checked the session first.
            if !state.may_write() {
                return;
            }
            data.set_size_on_disk(data.get_size_on_disk() + (state.added_bytes() - added));
            let tag = match player {
                PlayerTag::Loaded => data.create_tag(),
                PlayerTag::First(tag) => data.create_tag_for_player(tag),
            };
            let written = LevelData::level_dat_bytes(tag)
                .map_err(std::io::Error::other)
                .and_then(|bytes| Self::write_level_dat(&dir, &bytes));
            if let Err(e) = written {
                tracing::error!("{}: {e}", dir.join("level.dat").display());
            }
        });
    }

    pub(crate) fn save_with_players(&mut self, data: &mut LevelData, first_player: Option<CompoundTag>) {
        self.save_data(data, PlayerTag::First(first_player));
    }

    pub(crate) fn save_loaded(&mut self, data: &mut LevelData) {
        self.save_data(data, PlayerTag::Loaded);
    }

    /// The folder a dimension's chunks are in: `DIM-1` (made if missing) for the Nether, else the world's.
    pub(crate) fn chunk_dir(&self, dimension: &DimensionKind) -> PathBuf {
        if *dimension == DimensionKind::Hell {
            let dir = self.dir.join("DIM-1");
            let _ = std::fs::create_dir_all(&dir);
            dir
        } else {
            self.dir.clone()
        }
    }

    pub(crate) fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub(crate) fn players(&self) -> PlayerIo {
        PlayerIo::new(self.players_dir.clone(), self.io.clone())
    }
}

impl LevelStorage for FileLevelStorage {
    fn prepare_level(&mut self) -> Option<LevelData> {
        self.prepare()
    }

    fn check_session(&self) -> Result<(), StorageError> {
        self.check()
    }

    fn create_chunk_storage(&mut self, dimension: &DimensionKind) -> Option<Box<dyn ChunkStorage>> {
        Some(Box::new(OldChunkStorage::new(self.chunk_dir(dimension), true, self.io.clone())))
    }

    fn save_level_data_with_players(&mut self, data: &mut LevelData, first_player: Option<CompoundTag>) {
        self.save_with_players(data, first_player);
    }

    fn save_level_data(&mut self, data: &mut LevelData) {
        self.save_loaded(data);
    }

    fn get_data_file(&self, id: &str) -> Option<PathBuf> {
        Some(self.data_dir.join(format!("{id}.dat")))
    }

    fn data_files(&self) -> Option<DataFiles> {
        Some(DataFiles::new(self.data_dir.clone(), self.io.clone()))
    }

    fn player_io(&self) -> Option<PlayerIo> {
        Some(self.players())
    }

    fn flush(&mut self) {
        self.io.flush();
    }
}
