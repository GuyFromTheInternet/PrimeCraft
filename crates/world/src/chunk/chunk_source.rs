//! `world.level.chunk.ChunkSource`: what makes chunks for a level: the terrain generators (WP03), storage (WP10), and
//! the caches built on them (WP11).
//!
//! In b1.7.3 one interface served both the generators and the caches, and the level asked its cache for every chunk
//! it touched. Here the level holds its loaded chunks itself, in a [`super::ChunkMap`], so that reading a block is a
//! direct lookup; a chunk source makes chunks and hands them over. The server (WP11) owns its sources and the level
//! side by side, loads chunks into the level ([`crate::level::Level::insert_chunk`]) before the level is asked for
//! them, and runs population with the level borrowed ([`ChunkSource::post_process`]).

use super::LevelChunk;
use crate::level::Level;

/// See the module docs.
pub trait ChunkSource: Send {
    /// `hasChunk`: whether the source can give the chunk at `(x, z)` now. Generators always can.
    fn has_chunk(&self, x: i32, z: i32) -> bool;

    /// `hasChunksAround`: whether every chunk in the 5 × 5 square round `(x, z)` is there.
    fn has_chunks_around(&self, x: i32, z: i32) -> bool {
        for i in x - 2..=x + 2 {
            for j in z - 2..=z + 2 {
                if !self.has_chunk(i, j) {
                    return false;
                }
            }
        }
        true
    }

    /// `getChunk`: the chunk at `(x, z)`, made or read. The caller owns it.
    fn get_chunk(&mut self, x: i32, z: i32) -> Box<LevelChunk>;

    /// `create`: for most sources, [`ChunkSource::get_chunk`].
    fn create(&mut self, x: i32, z: i32) -> Box<LevelChunk> {
        self.get_chunk(x, z)
    }

    /// `postProcess`: populates the chunk at `(x, z)` in `level` (ores, trees, lakes, snow).
    fn post_process(&mut self, level: &mut Level, x: i32, z: i32);

    /// `save`: whether it finished.
    fn save(&mut self, force: bool) -> bool {
        let _ = force;
        true
    }

    /// `tick`: unloads what is due; whether there is more to do.
    fn tick(&mut self) -> bool {
        false
    }

    fn should_save(&self) -> bool {
        false
    }

    fn gather_stats(&self) -> String;
}
