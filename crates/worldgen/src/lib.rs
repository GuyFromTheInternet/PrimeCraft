//! `pc-worldgen`: world generation (Java: `net.minecraft.world.level.levelgen` without `synth`), bit-exact to b1.7.3
//! for the same seed, plus PrimeCraft's Konsent structure. Server side only.
//!
//! Generation splits in two, as in b1.7.3: *terrain* (a chunk's blocks from noise, surfaces and caves) depends only on
//! the seed and the chunk's position, so it runs on worker threads, many chunks at once; *population* (ores, trees,
//! lakes, springs, the Konsent, animals) writes into neighbouring chunks, so it runs on the level's owner, in the
//! order b1.7.3 runs it.
//!
//! Terrain:
//! - [`level_source_for`] picks a dimension's [`ChunkGenerator`], as `Dimension.createRandomLevelSource` did.
//! - [`ChunkGenerator::get_chunk`] fills a chunk's raw block array ([`ChunkBlocks`]), as b1.7.3's `getChunk` did
//!   before it wrapped the array in a `LevelChunk`.
//! - [`ChunkGenerator::generate_parallel`] makes many chunks at once on rayon's pool.
//!
//! A generator is immutable once made: its noise is shared by every thread. What b1.7.3 kept in the generator
//! between calls (scratch arrays, the biome source's last results, the random) lives in a [`TerrainScratch`] that
//! each worker owns, or is made fresh per chunk; b1.7.3 reseeded its random at the start of every chunk anyway.
//!
//! Population:
//! - [`LevelGenerator`] is a dimension's level source with its state between calls: it makes chunks, runs b1.7.3's
//!   population rule, and populates ([`population`]).
//! - [`feature`] holds the features population places; [`structure`] the Konsent.
//!
//! Work packages WP03 (terrain) and WP09 (population) (docs/WORK_PACKAGES.md).

pub mod cave;
pub mod feature;
pub mod flat_level_source;
pub mod hell_random_level_source;
pub mod population;
pub mod random_level_source;
pub mod sky_level_source;
pub mod structure;

pub use flat_level_source::FlatLevelSource;
pub use hell_random_level_source::HellRandomLevelSource;
pub use population::{LevelGenerator, MissingChunks};
pub use random_level_source::RandomLevelSource;
pub use sky_level_source::SkyLevelSource;

use pc_core::JavaRandom;
use pc_core::pos::ChunkPos;
use pc_world::biome::BiomeBlock;
use pc_world::dimension::{Dimension, DimensionKind};
use rayon::prelude::*;

/// The number of blocks in a chunk: 16 × 16 × 128.
pub const CHUNK_BLOCKS: usize = 32768;

/// A chunk's raw block ids, as b1.7.3's `byte[32768]`: index `x << 11 | z << 7 | y`. Ids are below 128, so the bytes
/// read the same signed or unsigned.
pub type ChunkBlocks = [u8; CHUNK_BLOCKS];

/// A zeroed [`ChunkBlocks`] on the heap, built there rather than on the stack.
pub fn new_chunk_blocks() -> Box<ChunkBlocks> {
    vec![0u8; CHUNK_BLOCKS].into_boxed_slice().try_into().expect("CHUNK_BLOCKS bytes")
}

/// What one terrain worker reuses from chunk to chunk: b1.7.3's scratch arrays, which it kept in the generator and in
/// the biome source. Give each thread its own. Its contents between calls mean nothing.
#[derive(Clone, Debug, Default)]
pub struct TerrainScratch {
    /// The chunk's biomes, temperatures and downfalls, as the last [`ChunkGenerator::get_chunk`] computed them.
    pub biome_block: BiomeBlock,
    /// The level sources' noise arrays.
    pub noise: NoiseScratch,
}

impl TerrainScratch {
    pub fn new() -> Self {
        Self::default()
    }
}

/// The level sources' noise arrays (Java's `buffer`, `pnr`, `ar`, `br`, `sr`, `dr` and the surface buffers), for
/// callers of `prepare_heights` and `build_surfaces`. Opaque.
#[derive(Clone, Debug, Default)]
pub struct NoiseScratch {
    pub(crate) buffer: Vec<f64>,
    pub(crate) pnr: Vec<f64>,
    pub(crate) ar: Vec<f64>,
    pub(crate) br: Vec<f64>,
    pub(crate) sr: Vec<f64>,
    pub(crate) dr: Vec<f64>,
    pub(crate) sand_buffer: Vec<f64>,
    pub(crate) gravel_buffer: Vec<f64>,
    pub(crate) depth_buffer: Vec<f64>,
}

impl NoiseScratch {
    /// The density grid the last `get_heights` computed (Java's `buffer`), laid out x, then z, then y.
    pub fn heights(&self) -> &[f64] {
        &self.buffer
    }
}

/// `v` as a slice of exactly `len` values, growing it if needed. The noise clears what it fills, so the old contents
/// do not matter.
pub(crate) fn sized(v: &mut Vec<f64>, len: usize) -> &mut [f64] {
    v.resize(len, 0.0);
    v
}

/// A dimension's level source (Java: the `ChunkSource` that `Dimension.createRandomLevelSource` returned).
#[derive(Clone, Debug)]
pub enum ChunkGenerator {
    /// The overworld's.
    Random(RandomLevelSource),
    /// The Nether's.
    Hell(HellRandomLevelSource),
    /// The sky dimension's.
    Sky(SkyLevelSource),
    /// A flat world's.
    Flat(FlatLevelSource),
}

/// `Dimension.createRandomLevelSource()`: the level source for a dimension of a level with this seed. It gets its own
/// copy of the dimension's biome source.
pub fn level_source_for(dimension: &Dimension, seed: i64) -> ChunkGenerator {
    match &dimension.kind {
        DimensionKind::Normal => ChunkGenerator::Random(RandomLevelSource::new(seed, dimension.biome_source.clone())),
        DimensionKind::Hell => ChunkGenerator::Hell(HellRandomLevelSource::new(seed)),
        DimensionKind::Sky => ChunkGenerator::Sky(SkyLevelSource::new(seed, dimension.biome_source.clone())),
        DimensionKind::Flat(layers) => ChunkGenerator::Flat(FlatLevelSource::new(layers)),
    }
}

impl ChunkGenerator {
    /// `getChunk(x, z)`'s terrain: fills `blocks` with chunk (`x`, `z`) after its heights, surfaces and caves, before
    /// population. Every byte is written.
    pub fn get_chunk(&self, scratch: &mut TerrainScratch, x: i32, z: i32, blocks: &mut ChunkBlocks) {
        match self {
            Self::Random(s) => s.get_chunk(scratch, x, z, blocks),
            Self::Hell(s) => s.get_chunk(scratch, x, z, blocks),
            Self::Sky(s) => s.get_chunk(scratch, x, z, blocks),
            Self::Flat(s) => s.get_chunk(x, z, blocks),
        }
    }

    /// [`Self::get_chunk`] drawing from `random`, reseeded for the chunk as b1.7.3's source reseeded its own random.
    /// The flat source draws nothing and leaves `random` alone. Population shares that random ([`population`]).
    pub fn get_chunk_with(
        &self,
        scratch: &mut TerrainScratch,
        random: &mut JavaRandom,
        x: i32,
        z: i32,
        blocks: &mut ChunkBlocks,
    ) {
        match self {
            Self::Random(s) => s.get_chunk_with(scratch, random, x, z, blocks),
            Self::Hell(s) => s.get_chunk_with(scratch, random, x, z, blocks),
            Self::Sky(s) => s.get_chunk_with(scratch, random, x, z, blocks),
            Self::Flat(s) => s.get_chunk(x, z, blocks),
        }
    }

    /// One chunk's terrain, with scratch of its own. For many chunks, keep a [`TerrainScratch`] and call
    /// [`Self::get_chunk`], or use [`Self::generate_parallel`].
    pub fn generate(&self, x: i32, z: i32) -> Box<ChunkBlocks> {
        let mut blocks = new_chunk_blocks();
        self.get_chunk(&mut TerrainScratch::new(), x, z, &mut blocks);
        blocks
    }

    /// The terrain of many chunks at once, on rayon's pool, one scratch per worker. The result is in the order of
    /// `chunks`, and each chunk is exactly what [`Self::get_chunk`] makes of it alone.
    pub fn generate_parallel(&self, chunks: &[ChunkPos]) -> Vec<Box<ChunkBlocks>> {
        chunks
            .par_iter()
            .map_init(TerrainScratch::new, |scratch, pos| {
                let mut blocks = new_chunk_blocks();
                self.get_chunk(scratch, pos.x, pos.z, &mut blocks);
                blocks
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_send_sync<T: Send + Sync>() {}

    #[test]
    fn generators_are_shareable() {
        assert_send_sync::<ChunkGenerator>();
    }

    #[test]
    fn parallel_matches_serial() {
        let dimension = Dimension::new(DimensionKind::Normal, 77);
        let generator = level_source_for(&dimension, 77);
        let chunks: Vec<ChunkPos> = (-2..2).flat_map(|x| (-2..2).map(move |z| ChunkPos::new(x, z))).collect();
        let parallel = generator.generate_parallel(&chunks);
        let mut scratch = TerrainScratch::new();
        for (pos, got) in chunks.iter().zip(&parallel) {
            let mut want = new_chunk_blocks();
            generator.get_chunk(&mut scratch, pos.x, pos.z, &mut want);
            assert!(got[..] == want[..], "chunk {pos:?}");
        }
    }
}
