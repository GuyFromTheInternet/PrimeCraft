//! The folder of saved worlds (Java: `world.level.storage.LevelStorageSource`): listing, opening, renaming,
//! deleting and converting them.

use crate::error::StorageError;
use crate::level_data::LevelData;
use crate::level_storage::LevelStorage;
use crate::level_summary::LevelSummary;
use pc_world::progress::ProgressListener;

/// `LevelStorageSource`.
pub trait LevelStorageSource {
    /// `getName()`: the format's name.
    fn get_name(&self) -> &'static str;

    /// `selectLevel(levelId, createPlayerDir)`: opens the world, writing its `session.lock`.
    fn select_level(&self, level_id: &str, create_player_dir: bool) -> Result<Box<dyn LevelStorage>, StorageError>;

    /// `getLevelList()`: the worlds there are, unsorted.
    fn get_level_list(&self) -> Vec<LevelSummary>;

    /// `clearAll()`: Java closed the process's cached region files here. Each open world's IO thread owns its own,
    /// and closes them when the world's storage goes, so there is nothing to do.
    fn clear_all(&self) {}

    /// `getDataTagFor(levelId)`: the world's `LevelData`, from `level.dat` or `level.dat_old`.
    fn get_data_tag_for(&self, level_id: &str) -> Option<LevelData>;

    /// `deleteLevel(levelId)`: deletes the world's folder and all in it.
    fn delete_level(&self, level_id: &str);

    /// `renameLevel(levelId, newLevelName)`: sets `LevelName` in `level.dat`.
    fn rename_level(&self, level_id: &str, new_level_name: &str);

    /// `requiresConversion(levelId)`.
    fn requires_conversion(&self, level_id: &str) -> bool;

    /// `convertLevel(levelId, progress)`: converts the world to this format, reporting progress.
    fn convert_level(&self, level_id: &str, progress: &mut dyn ProgressListener) -> bool;
}
