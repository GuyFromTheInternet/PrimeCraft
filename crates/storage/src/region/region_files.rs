//! The cache of open region files (Java: `net.minecraft.world.level.storage.RegionFiles`).
//!
//! Java keeps one static map for the whole process, from file to a `SoftReference` to its `RegionFile`. Here the cache
//! is a value its owner holds (the storage's IO thread), as PORTING.md asks of changing statics. Its rules are
//! b1.7.3's: a file stays open once opened; asking for a new one while 256 are open closes them all first.
//!
//! The one difference: a `SoftReference` lets the garbage collector close a file under memory pressure, at moments
//! nothing can predict. Here a file closes only when the cache is cleared. Nothing a player sees depends on it.

use super::region_file::{RawChunk, RegionError, RegionFile};
use pc_nbt::CompoundTag;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// How many region files can be open before the cache closes them all.
pub const MAX_OPEN: usize = 256;

/// `RegionFiles`.
#[derive(Debug, Default)]
pub struct RegionFiles {
    files: HashMap<PathBuf, RegionFile>,
}

impl RegionFiles {
    pub fn new() -> Self {
        Self::default()
    }

    /// The region file holding chunk `x, z` of the level in `dir`: `dir/region/r.<x >> 5>.<z >> 5>.mcr`.
    pub fn region_path(dir: &Path, x: i32, z: i32) -> PathBuf {
        dir.join("region").join(format!("r.{}.{}.mcr", x >> 5, z >> 5))
    }

    /// `get(dir, x, z)`: the open file for chunk `x, z`, opening (and creating) it if needed.
    pub fn get(&mut self, dir: &Path, x: i32, z: i32) -> Result<&mut RegionFile, RegionError> {
        let path = Self::region_path(dir, x, z);
        if !self.files.contains_key(&path) {
            let region_dir = dir.join("region");
            if !region_dir.exists() {
                // Java ignores the result of mkdirs; opening the file then fails if it failed.
                let _ = std::fs::create_dir_all(&region_dir);
            }
            if self.files.len() >= MAX_OPEN {
                self.close_all();
            }
            let file = RegionFile::open(path.clone())?;
            self.files.insert(path.clone(), file);
        }
        self.files.get_mut(&path).ok_or(RegionError::OutOfBounds { x, z })
    }

    /// `closeAll()`: closes every open file and empties the cache.
    pub fn close_all(&mut self) {
        self.files.clear();
    }

    /// The number of files open now.
    pub fn open_count(&self) -> usize {
        self.files.len()
    }

    /// `takeAddedBytes(dir, x, z)`.
    pub fn take_added_bytes(&mut self, dir: &Path, x: i32, z: i32) -> Result<i32, RegionError> {
        Ok(self.get(dir, x, z)?.take_added_bytes())
    }

    /// `getChunkInput(dir, x, z)`: the stored bytes of chunk `x, z`, or `None` where Java returns null.
    pub fn get_chunk_input(&mut self, dir: &Path, x: i32, z: i32) -> Result<Option<RawChunk>, RegionError> {
        self.get(dir, x, z)?.read_chunk(x & 31, z & 31)
    }

    /// `getChunkOutput(dir, x, z)` and its close: writes already-zlibbed chunk data, stamped with the current second.
    pub fn write_chunk(&mut self, dir: &Path, x: i32, z: i32, data: &[u8]) -> Result<(), RegionError> {
        self.get(dir, x, z)?.write_chunk(x & 31, z & 31, data)
    }

    /// As [`RegionFiles::write_chunk`], zlibbing the compound first.
    pub fn write_chunk_nbt(&mut self, dir: &Path, x: i32, z: i32, tag: &CompoundTag) -> Result<(), RegionError> {
        self.get(dir, x, z)?.write_chunk_nbt(x & 31, z & 31, "", tag)
    }
}
