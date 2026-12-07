//! The folder of saved worlds in the Alpha format (Java: `world.level.storage.FileLevelStorageSource`), and what the
//! McRegion source keeps of it: reading `level.dat` for the list, renaming, deleting.
//!
//! Folders are listed in name order. Java listed them in the file system's order; nothing that order decided is kept
//! (the world list is sorted, and the conversion sorts its chunks by region).

use crate::error::StorageError;
use crate::file_level_storage::FileLevelStorage;
use crate::level_data::LevelData;
use crate::level_storage::LevelStorage;
use crate::level_storage_source::LevelStorageSource;
use crate::level_summary::LevelSummary;
use pc_world::progress::ProgressListener;
use std::path::{Path, PathBuf};

/// A folder's entries, sorted by name; none if it cannot be listed (Java's `listFiles` returned null).
pub(crate) fn list_sorted(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    paths
}

/// `deleteFiles(files)`: deletes each, folders with all in them first. Failures are ignored, as Java ignored them.
pub(crate) fn delete_files(files: &[PathBuf]) {
    for file in files {
        if file.is_dir() {
            delete_files(&list_sorted(file));
            let _ = std::fs::remove_dir(file);
        } else {
            let _ = std::fs::remove_file(file);
        }
    }
}

/// Reads one `level.dat`, logging failures as Java printed them.
fn read_data(path: &Path) -> Option<LevelData> {
    let read = std::fs::read(path).map_err(pc_nbt::NbtError::from).and_then(|b| LevelData::read_level_dat(&b));
    match read {
        Ok(data) => Some(data),
        Err(e) => {
            tracing::error!("{}: {e}", path.display());
            None
        }
    }
}

/// `FileLevelStorageSource`.
#[derive(Clone, Debug)]
pub struct FileLevelStorageSource {
    pub(crate) base_dir: PathBuf,
}

impl FileLevelStorageSource {
    /// `new FileLevelStorageSource(baseDir)`: makes the folder if it is missing.
    pub fn new(base_dir: impl Into<PathBuf>) -> Self {
        let base_dir = base_dir.into();
        if !base_dir.exists() {
            let _ = std::fs::create_dir_all(&base_dir);
        }
        FileLevelStorageSource { base_dir }
    }

    pub fn base_dir(&self) -> &Path {
        &self.base_dir
    }

    /// `getDataTagFor(levelId)`.
    pub fn data_tag_for(&self, level_id: &str) -> Option<LevelData> {
        let dir = self.base_dir.join(level_id);
        if !dir.exists() {
            return None;
        }
        for name in ["level.dat", "level.dat_old"] {
            let file = dir.join(name);
            if file.exists() {
                if let Some(data) = read_data(&file) {
                    return Some(data);
                }
            }
        }
        None
    }

    /// `deleteLevel(levelId)`.
    pub fn delete(&self, level_id: &str) {
        let dir = self.base_dir.join(level_id);
        if dir.exists() {
            delete_files(&list_sorted(&dir));
            let _ = std::fs::remove_dir(&dir);
        }
    }

    /// `renameLevel(levelId, newLevelName)`: rewrites `level.dat` in place with the new name. Failures are logged.
    pub fn rename(&self, level_id: &str, new_level_name: &str) {
        let file = self.base_dir.join(level_id).join("level.dat");
        if !file.exists() {
            return;
        }
        let renamed = std::fs::read(&file).map_err(StorageError::from).and_then(|bytes| {
            let (name, mut root) = pc_nbt::read_compressed(&bytes)?;
            if let Some(data) = root.get_compound_mut("Data") {
                data.put_string("LevelName", new_level_name);
            } else {
                // getCompound gave a new compound, not in the root: the name went nowhere.
                return Ok(());
            }
            std::fs::write(&file, pc_nbt::write_compressed(&name, &root)?)?;
            Ok(())
        });
        if let Err(e) = renamed {
            tracing::error!("{}: {e}", file.display());
        }
    }
}

impl LevelStorageSource for FileLevelStorageSource {
    fn get_name(&self) -> &'static str {
        "Old Format"
    }

    fn select_level(&self, level_id: &str, create_player_dir: bool) -> Result<Box<dyn LevelStorage>, StorageError> {
        Ok(Box::new(FileLevelStorage::new(&self.base_dir, level_id, create_player_dir)?))
    }

    /// `World1` to `World5`, the Alpha game's five slots.
    fn get_level_list(&self) -> Vec<LevelSummary> {
        (1..=5)
            .filter_map(|i| {
                let id = format!("World{i}");
                let data = self.data_tag_for(&id)?;
                Some(LevelSummary::new(&id, "", data.get_last_played(), data.get_size_on_disk(), false))
            })
            .collect()
    }

    fn get_data_tag_for(&self, level_id: &str) -> Option<LevelData> {
        self.data_tag_for(level_id)
    }

    fn delete_level(&self, level_id: &str) {
        self.delete(level_id);
    }

    fn rename_level(&self, level_id: &str, new_level_name: &str) {
        self.rename(level_id, new_level_name);
    }

    fn requires_conversion(&self, _level_id: &str) -> bool {
        false
    }

    fn convert_level(&self, _level_id: &str, _progress: &mut dyn ProgressListener) -> bool {
        false
    }
}
