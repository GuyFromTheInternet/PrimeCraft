//! `pc-storage`: saves (Java: `net.minecraft.world.level.storage` and `level.chunk.storage`), compatible with b1.7.3
//! both ways: McRegion region files, `level.dat`, player files, saved data (maps).
//!
//! Disk work happens off the tick thread: the server hands chunks over as snapshots to save, and asks for chunks to
//! load, and both come back through channels.
//!
//! Work packages WP01 (region files, `level.dat`) and WP10 (the rest) (docs/WORK_PACKAGES.md).

pub mod level_data;
pub mod region;

pub use level_data::LevelData;
pub use region::{RawChunk, RegionError, RegionFile, RegionFiles};
