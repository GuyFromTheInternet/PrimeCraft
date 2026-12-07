//! The folder of saved worlds in the McRegion format, the one b1.7.3 plays (Java:
//! `world.level.storage.McRegionLevelStorageSource`), with the conversion of Alpha worlds.
//!
//! Converting copies every Alpha chunk file (`<x>/<z>/c.<x>.<z>.dat`, gzipped) into its region file, as zlibbed data
//! stamped with the current second, skipping chunks the region already has; then marks `level.dat` as McRegion and
//! deletes the Alpha folders. Progress goes in the same steps as Java's: one for each chunk file, then one for each
//! folder deleted. The conversion runs on the caller's thread, as Java's did on the screen's.

use crate::error::StorageError;
use crate::file_level_storage_source::{FileLevelStorageSource, delete_files, list_sorted};
use crate::io_thread::IoMode;
use crate::level_data::LevelData;
use crate::level_storage::LevelStorage;
use crate::level_storage_source::LevelStorageSource;
use crate::level_summary::LevelSummary;
use crate::mc_region_level_storage::{MCREGION_VERSION, McRegionLevelStorage};
use crate::old_chunk_file::{OldChunkFile, is_chunk_folder_name, parse_chunk_name};
use crate::region::RegionFiles;
use pc_world::progress::ProgressListener;
use std::path::{Path, PathBuf};

/// `McRegionLevelStorageSource`.
#[derive(Clone, Debug)]
pub struct McRegionLevelStorageSource {
    files: FileLevelStorageSource,
}

/// `(int) Math.round(100.0 * progress / total)`.
fn percent(progress: usize, total: usize) -> i32 {
    let x = 100.0 * progress as f64 / total as f64;
    // Math.round is floor(x + 0.5); NaN (no files at all) gives 0.
    (x + 0.5).floor() as i64 as i32
}

impl McRegionLevelStorageSource {
    /// `new McRegionLevelStorageSource(dir)`: makes the folder if it is missing.
    pub fn new(base_dir: impl Into<PathBuf>) -> Self {
        McRegionLevelStorageSource { files: FileLevelStorageSource::new(base_dir) }
    }

    pub fn base_dir(&self) -> &Path {
        self.files.base_dir()
    }

    /// `selectLevel(levelId, createPlayerDir)` as the concrete type, with the IO run as `mode` says.
    pub fn select(
        &self,
        level_id: &str,
        create_player_dir: bool,
        mode: IoMode,
    ) -> Result<McRegionLevelStorage, StorageError> {
        McRegionLevelStorage::with_mode(self.base_dir(), level_id, create_player_dir, mode)
    }

    /// `findChunkFiles(dir, chunkFiles, folders)`: the Alpha folders (one or two base-36 digits) two deep, and the
    /// chunk files in them.
    fn find_chunk_files(dir: &Path, chunk_files: &mut Vec<OldChunkFile>, folders: &mut Vec<PathBuf>) {
        let is_folder =
            |p: &PathBuf| p.is_dir() && p.file_name().and_then(|n| n.to_str()).is_some_and(is_chunk_folder_name);
        for x_folder in list_sorted(dir).into_iter().filter(is_folder) {
            for z_folder in list_sorted(&x_folder).into_iter().filter(is_folder) {
                for chunk in list_sorted(&z_folder) {
                    let name = chunk.file_name().and_then(|n| n.to_str()).unwrap_or_default();
                    if parse_chunk_name(name).is_none() {
                        continue;
                    }
                    match OldChunkFile::new(chunk.clone()) {
                        Some(file) => chunk_files.push(file),
                        None => tracing::warn!("{}: chunk position out of range, skipped", chunk.display()),
                    }
                }
            }
            folders.push(x_folder);
        }
    }

    /// `convertChunkFiles(dir, chunkFiles, progress, total, listener)`.
    fn convert_chunk_files(
        dir: &Path,
        chunk_files: &mut [OldChunkFile],
        mut progress: usize,
        total: usize,
        listener: &mut dyn ProgressListener,
    ) {
        chunk_files.sort_by(OldChunkFile::compare_to);
        let mut regions = RegionFiles::new();
        for chunk_file in chunk_files.iter() {
            let (x, z) = (chunk_file.x, chunk_file.z);
            let converted = regions.get(dir, x, z).map_err(StorageError::from).and_then(|region| {
                if region.has_chunk(x & 31, z & 31) {
                    return Ok(());
                }
                let bytes = std::fs::read(&chunk_file.file)?;
                let (nbt, stop) = pc_nbt::io::inflate_gzip(&bytes);
                if let Some(e) = stop {
                    // The copy stopped at the exception, before the chunk was closed into the region.
                    return Err(e.into());
                }
                region.write_chunk(x & 31, z & 31, &pc_nbt::io::zlib(&nbt))?;
                Ok(())
            });
            if let Err(e) = converted {
                tracing::error!("{}: {e}", chunk_file.file.display());
            }
            progress += 1;
            listener.progress_stage_percentage(percent(progress, total));
        }
        regions.close_all();
    }

    /// `deleteFolders(folders, progress, total, listener)`.
    fn delete_folders(folders: &[PathBuf], mut progress: usize, total: usize, listener: &mut dyn ProgressListener) {
        for folder in folders {
            delete_files(&list_sorted(folder));
            let _ = std::fs::remove_dir(folder);
            progress += 1;
            listener.progress_stage_percentage(percent(progress, total));
        }
    }
}

impl LevelStorageSource for McRegionLevelStorageSource {
    fn get_name(&self) -> &'static str {
        "Scaevolus' McRegion"
    }

    fn select_level(&self, level_id: &str, create_player_dir: bool) -> Result<Box<dyn LevelStorage>, StorageError> {
        Ok(Box::new(self.select(level_id, create_player_dir, IoMode::Thread)?))
    }

    /// Every folder with a readable `level.dat`; one whose version is not McRegion's needs converting.
    fn get_level_list(&self) -> Vec<LevelSummary> {
        let mut list = Vec::new();
        for dir in list_sorted(self.base_dir()) {
            if !dir.is_dir() {
                continue;
            }
            let Some(name) = dir.file_name().and_then(|n| n.to_str()) else { continue };
            let Some(data) = self.files.data_tag_for(name) else { continue };
            let requires_conversion = data.get_storage_version() != MCREGION_VERSION;
            let level_name = if data.get_level_name().is_empty() { name } else { data.get_level_name() };
            list.push(LevelSummary::new(
                name,
                level_name,
                data.get_last_played(),
                data.get_size_on_disk(),
                requires_conversion,
            ));
        }
        list
    }

    fn get_data_tag_for(&self, level_id: &str) -> Option<LevelData> {
        self.files.data_tag_for(level_id)
    }

    fn delete_level(&self, level_id: &str) {
        self.files.delete(level_id);
    }

    fn rename_level(&self, level_id: &str, new_level_name: &str) {
        self.files.rename(level_id, new_level_name);
    }

    /// An Alpha world: version 0. Other versions show as needing conversion in the list, but are not converted.
    fn requires_conversion(&self, level_id: &str) -> bool {
        self.files.data_tag_for(level_id).is_some_and(|d| d.get_storage_version() == 0)
    }

    fn convert_level(&self, level_id: &str, progress: &mut dyn ProgressListener) -> bool {
        progress.progress_stage_percentage(0);
        let (mut chunk_files, mut folders, mut hell_chunk_files, mut hell_folders) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let dir = self.base_dir().join(level_id);
        let hell_dir = dir.join("DIM-1");
        tracing::info!("Scanning folders...");
        Self::find_chunk_files(&dir, &mut chunk_files, &mut folders);
        if hell_dir.exists() {
            Self::find_chunk_files(&hell_dir, &mut hell_chunk_files, &mut hell_folders);
        }
        let total = chunk_files.len() + hell_chunk_files.len() + folders.len() + hell_folders.len();
        tracing::info!("Total conversion count is {total}");
        Self::convert_chunk_files(&dir, &mut chunk_files, 0, total, progress);
        Self::convert_chunk_files(&hell_dir, &mut hell_chunk_files, chunk_files.len(), total, progress);
        let Some(mut data) = self.files.data_tag_for(level_id) else {
            // Java failed here with a NullPointerException, the chunks converted and the folders kept.
            tracing::error!("{}: no level.dat to mark as converted", dir.display());
            return false;
        };
        data.set_storage_version(MCREGION_VERSION);
        match self.select(level_id, false, IoMode::Inline) {
            Ok(mut storage) => storage.save_level_data(&mut data),
            Err(e) => tracing::error!("{}: {e}", dir.display()),
        }
        let converted = chunk_files.len() + hell_chunk_files.len();
        Self::delete_folders(&folders, converted, total, progress);
        if hell_dir.exists() {
            Self::delete_folders(&hell_folders, converted + folders.len(), total, progress);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_rounds_as_java() {
        assert_eq!(percent(0, 11), 0);
        assert_eq!(percent(1, 11), 9);
        assert_eq!(percent(6, 11), 55);
        assert_eq!(percent(11, 11), 100);
        assert_eq!(percent(1, 8), 13);
        assert_eq!(percent(0, 0), 0);
    }
}
