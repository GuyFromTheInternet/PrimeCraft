//! `client.renderer.terrain.BiomeCache`: the temperature and downfall of every column of a level, a chunk's worth at a
//! time, kept once worked out. The colours of grass, tall grass and leaves come from them.
//!
//! A level's biomes never change, so what is kept is never stale, and since a chunk's columns are never changed once
//! kept, any thread may read them. A chunk not yet kept is worked out by whichever thread first asks. Working out one
//! column at a time, as b1.7.3's blocks did (three layers of noise for every block of grass), was the dearest part of
//! building a section. Each value here is exactly what the level's biome source gives for its column on its own: the
//! noise at a point does not depend on the area asked for.
//!
//! Java gave each thread a copy of the biome source, whose results it kept in arrays of its own. The Rust biome source
//! is shared and writes its results where it is told, so the cache keeps one source for every thread.

use pc_world::biome::{BiomeBlock, BiomeSource};
use pc_world::chunk::ChunkMap;
use std::sync::{Arc, RwLock};

/// How many chunks may be kept before those far from the camera are let go.
const KEEP: usize = 4096;

/// The temperature and downfall of the 256 columns of one chunk, by `(x & 15) << 4 | (z & 15)`.
pub struct Column {
    pub chunk_x: i32,
    pub chunk_z: i32,
    pub temperature: [f64; 256],
    pub downfall: [f64; 256],
}

impl Column {
    /// The index of the column at block x, z.
    #[inline]
    pub fn index(x: i32, z: i32) -> usize {
        ((x & 15) << 4 | (z & 15)) as usize
    }
}

/// See the module docs.
pub struct BiomeCache {
    source: BiomeSource,
    columns: RwLock<ChunkMap<Arc<Column>>>,
}

impl BiomeCache {
    pub fn new(source: BiomeSource) -> Self {
        Self { source, columns: RwLock::new(ChunkMap::new()) }
    }

    /// The biome source the cache works from, answering as the level's does.
    pub fn source(&self) -> &BiomeSource {
        &self.source
    }

    /// `column`: the chunk of columns at chunk x, z, worked out now if it is not kept yet.
    pub fn column(&self, chunk_x: i32, chunk_z: i32) -> Arc<Column> {
        if let Some(c) = self.columns.read().unwrap_or_else(|e| e.into_inner()).get(chunk_x, chunk_z) {
            return c.clone();
        }

        let mut block = BiomeBlock::new();
        self.source.get_biome_block(&mut block, chunk_x << 4, chunk_z << 4, 16, 16);
        let mut column = Column { chunk_x, chunk_z, temperature: [0.0; 256], downfall: [0.0; 256] };
        // The biome source's arrays run along x first, then z: [dx * 16 + dz].
        for dx in 0..16 {
            for dz in 0..16 {
                column.temperature[dx << 4 | dz] = block.temperatures[dx * 16 + dz];
                column.downfall[dx << 4 | dz] = block.downfalls[dx * 16 + dz];
            }
        }

        // Another thread may have worked the same chunk out meanwhile: the first kept wins, as putIfAbsent did. Both
        // are the same values.
        let mut columns = self.columns.write().unwrap_or_else(|e| e.into_inner());
        if let Some(raced) = columns.get(chunk_x, chunk_z) {
            return raced.clone();
        }
        let column = Arc::new(column);
        columns.insert(chunk_x, chunk_z, column.clone());
        column
    }

    pub fn temperature(&self, x: i32, z: i32) -> f64 {
        self.column(x >> 4, z >> 4).temperature[Column::index(x, z)]
    }

    pub fn downfall(&self, x: i32, z: i32) -> f64 {
        self.column(x >> 4, z >> 4).downfall[Column::index(x, z)]
    }

    /// `trim`: lets go of the chunks furthest from chunk x, z while more than [`KEEP`] are kept: those more than 64
    /// chunks away along x or z, then 32, and so on down to 8, until no more than half of `KEEP` are left.
    pub fn trim(&self, chunk_x: i32, chunk_z: i32) {
        let mut columns = self.columns.write().unwrap_or_else(|e| e.into_inner());
        if columns.len() <= KEEP {
            return;
        }

        let mut radius = 64;
        let mut far = Vec::new();
        while columns.len() > KEEP / 2 && radius >= 8 {
            far.clear();
            far.extend(columns.iter().filter_map(|(x, z, c)| {
                ((c.chunk_x - chunk_x).abs() > radius || (c.chunk_z - chunk_z).abs() > radius).then_some((x, z))
            }));
            for &(x, z) in &far {
                columns.remove(x, z);
            }
            radius /= 2;
        }
    }

    /// How many chunks are kept.
    pub fn size(&self) -> usize {
        self.columns.read().unwrap_or_else(|e| e.into_inner()).len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_column_is_what_the_source_gives_for_it_alone() {
        let source = BiomeSource::new(42);
        let cache = BiomeCache::new(source.clone());
        for (x, z) in [(0, 0), (-1, -1), (17, -300), (1000, 15), (-4097, 33)] {
            let s = source.sample(x, z);
            assert_eq!(cache.temperature(x, z).to_bits(), s.temperature.to_bits(), "temperature at {x} {z}");
            assert_eq!(cache.downfall(x, z).to_bits(), s.downfall.to_bits(), "downfall at {x} {z}");
        }
    }

    #[test]
    fn trimming_keeps_the_chunks_near_the_camera() {
        let cache = BiomeCache::new(BiomeSource::new(1));
        for x in -40..40 {
            for z in -30..30 {
                cache.column(x, z);
            }
        }
        assert_eq!(cache.size(), 4800);
        cache.trim(0, 0);
        // Radius 64 removes none of these, radius 32 those 33 or more chunks away along x (3900 are left, still more
        // than half of KEEP), radius 16 all but 33 x 33.
        assert_eq!(cache.size(), 33 * 33);
        assert!(cache.columns.read().unwrap().contains(16, -16));
        assert!(!cache.columns.read().unwrap().contains(17, 0));
    }
}
