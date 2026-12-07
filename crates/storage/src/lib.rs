//! `pc-storage`: saves (Java: `net.minecraft.world.level.storage` and `level.chunk.storage`), compatible with b1.7.3
//! both ways: McRegion region files, `level.dat`, player files, saved data (maps), and Alpha worlds to convert.
//!
//! Disk work happens off the tick thread, on each open world's IO thread ([`io_thread`]): the tick thread hands
//! chunks over as snapshots to save, and asks for chunks to load, and both go through it in order.
//!
//! Work packages WP01 (region files, `level.dat`) and WP10 (the rest) (docs/WORK_PACKAGES.md).

pub mod chunk;
pub mod entities;
pub mod error;
pub mod file_level_storage;
pub mod file_level_storage_source;
pub mod io_thread;
pub mod level_data;
pub mod level_info;
pub mod level_storage;
pub mod level_storage_source;
pub mod level_summary;
pub mod mc_region_level_storage;
pub mod mc_region_level_storage_source;
pub mod memory_level_storage;
pub mod old_chunk_file;
pub mod player_io;
pub mod region;
pub mod saved_data_storage;

pub use chunk::{ChunkData, ChunkSnapshot, ChunkStorage, McRegionChunkStorage, OldChunkStorage};
pub use error::StorageError;
pub use file_level_storage::FileLevelStorage;
pub use file_level_storage_source::FileLevelStorageSource;
pub use io_thread::{IoHandle, IoMode};
pub use level_data::LevelData;
pub use level_storage::{DataFiles, LevelStorage};
pub use level_storage_source::LevelStorageSource;
pub use level_summary::LevelSummary;
pub use mc_region_level_storage::{MCREGION_VERSION, McRegionLevelStorage};
pub use mc_region_level_storage_source::McRegionLevelStorageSource;
pub use memory_level_storage::MemoryLevelStorage;
pub use player_io::PlayerIo;
pub use region::{RawChunk, RegionError, RegionFile, RegionFiles};
pub use saved_data_storage::SavedDataStorage;
