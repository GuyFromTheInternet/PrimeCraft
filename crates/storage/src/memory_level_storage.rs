//! A world with no files (Java: `world.level.storage.MemoryLevelStorage`): nothing is read, nothing is kept. The
//! client's own copy of a server's world uses it.

use crate::chunk::ChunkStorage;
use crate::error::StorageError;
use crate::level_data::LevelData;
use crate::level_storage::{DataFiles, LevelStorage};
use pc_nbt::CompoundTag;
use pc_world::dimension::DimensionKind;
use std::path::PathBuf;

/// `MemoryLevelStorage`.
#[derive(Clone, Copy, Debug, Default)]
pub struct MemoryLevelStorage;

impl LevelStorage for MemoryLevelStorage {
    fn prepare_level(&mut self) -> Option<LevelData> {
        None
    }

    fn check_session(&self) -> Result<(), StorageError> {
        Ok(())
    }

    fn create_chunk_storage(&mut self, _dimension: &DimensionKind) -> Option<Box<dyn ChunkStorage>> {
        None
    }

    fn save_level_data_with_players(&mut self, _data: &mut LevelData, _first_player: Option<CompoundTag>) {}

    fn save_level_data(&mut self, _data: &mut LevelData) {}

    fn get_data_file(&self, _id: &str) -> Option<PathBuf> {
        None
    }

    fn data_files(&self) -> Option<DataFiles> {
        None
    }
}
