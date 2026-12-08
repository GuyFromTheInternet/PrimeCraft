//! Population (Java: the `postProcess` half of `RandomLevelSource`, `HellRandomLevelSource`, `SkyLevelSource` and
//! `FlatLevelSource`, and the population rule of `ServerChunkCache.create`): what a dimension's level source places
//! into the level once a chunk's neighbours are there, and when.
//!
//! [`LevelGenerator`] is b1.7.3's level source object as a whole: the immutable terrain ([`ChunkGenerator`]) and what
//! the Java object kept between calls. That state matters:
//!
//! - **One random for terrain and population.** The overworld and the sky reseed it at the start of each `getChunk`
//!   and `postProcess`, but a chunk made in the middle of a population (see below) reseeds it under the population,
//!   which goes on drawing from where the terrain left it. The Nether never reseeds it in `postProcess` at all:
//!   population draws on from the state the last `getChunk` or `postProcess` left. So [`LevelGenerator::make_chunk`]
//!   draws the terrain from the same random, and terrain made elsewhere (on worker threads) must hand back the
//!   random's state after it ([`ChunkGenerator::get_chunk_with`], [`LevelGenerator::random_mut`]).
//! - **The Konsent's planned sites**, kept for the overworld.
//!
//! The population rule ([`LevelGenerator::populate_around`]): when a chunk (x, z) comes in, b1.7.3 populates (x, z),
//! (x − 1, z), (x, z − 1) and (x − 1, z − 1), each if it is not populated yet and the chunks east, south and
//! south-east of it are loaded. A population writes into those four chunks only.
//!
//! **Chunks made during a population.** The single-player game's chunk cache made any chunk a block read asked for.
//! Vanilla features never read outside the four chunks, but the Konsent's crane truck does
//! ([`KonsentBuilding`]): every chunk that decorates part of a site reads the truck's 30 columns. With
//! [`MissingChunks::Create`] (the default, as the single-player game) such a read makes the chunk there and then,
//! with the population rule run for it, nested inside the population that asked; this reseeds the shared random and
//! can populate chunks that build the same site, which changes the box the outer build draws in, all as in Java. With
//! [`MissingChunks::Air`] the read sees air, as b1.7.3's dedicated server and WP24's `LightRef` did.
//!
//! What the server must do (WP11): hold one `LevelGenerator` per level, put chunks in through it
//! ([`LevelGenerator::create_chunk`]), or put them in itself and then call [`LevelGenerator::populate_around`], in
//! the order the chunks come in. Set [`LevelGenerator::load`] to read chunks from storage before generating them,
//! as `ServerChunkCache.create` did.

use crate::feature::{
    AnyTree, CactusFeature, ClayFeature, DeadBushFeature, Feature, FlowerFeature, HellFireFeature, HellPortalFeature,
    HellSpringFeature, LakeFeature, LightGemFeature, MonsterRoomFeature, OreFeature, PumpkinFeature, ReedsFeature,
    SpringFeature, TallgrassFeature,
};
use crate::random_level_source::RandomLevelSource;
use crate::structure::KonsentSites;
use crate::{ChunkGenerator, TerrainScratch, level_source_for, new_chunk_blocks};
use pc_core::JavaRandom;
use pc_world::biome::BiomeId;
use pc_world::chunk::{ChunkSource, LevelChunk};
use pc_world::dimension::Dimension;
use pc_world::ids::block;
use pc_world::level::Level;
use pc_world::material;
use std::sync::Arc;

/// What a population does when it reads a block of a chunk that is not loaded. See the module docs.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum MissingChunks {
    /// The chunk is made there and then, and the population rule runs for it: the single-player game.
    #[default]
    Create,
    /// The read sees air and nothing is made: b1.7.3's dedicated server, and WP24's `LightRef`.
    Air,
}

/// Reads a chunk from storage, or `None` to generate it (`ServerChunkCache.load`). It takes the level mutably: a
/// stored chunk's entities go into the level's arena as it is read (`pc_storage::chunk::finish_load`).
pub type ChunkLoader = Box<dyn FnMut(&mut Level, i32, i32) -> Option<Box<LevelChunk>> + Send>;

/// A dimension's level source with its state between calls. See the module docs.
pub struct LevelGenerator {
    terrain: Arc<ChunkGenerator>,
    seed: i64,
    /// The source's random (Java: `this.random`).
    random: JavaRandom,
    scratch: TerrainScratch,
    /// The overworld's Konsent sites. The other dimensions have none.
    konsent: KonsentSites,
    /// `postProcess`'s temperature buffer for the snow.
    temperatures: Vec<f64>,
    /// What a read of a missing chunk does.
    pub missing_chunks: MissingChunks,
    /// Tried before generating, in [`Self::create_chunk`].
    pub load: Option<ChunkLoader>,
}

impl std::fmt::Debug for LevelGenerator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LevelGenerator")
            .field("seed", &self.seed)
            .field("missing_chunks", &self.missing_chunks)
            .field("load", &self.load.is_some())
            .finish_non_exhaustive()
    }
}

impl LevelGenerator {
    /// `Dimension.createRandomLevelSource()`: the level source for a dimension of a level with this seed.
    pub fn new(dimension: &Dimension, seed: i64) -> Self {
        Self::with_terrain(Arc::new(level_source_for(dimension, seed)), seed)
    }

    /// A level source over terrain already made, which other threads may share.
    pub fn with_terrain(terrain: Arc<ChunkGenerator>, seed: i64) -> Self {
        Self {
            terrain,
            seed,
            // Java's constructor seeded it with the world seed; every use reseeds it or follows a terrain that did.
            random: JavaRandom::new(seed),
            scratch: TerrainScratch::new(),
            konsent: KonsentSites::new(seed),
            temperatures: Vec::new(),
            missing_chunks: MissingChunks::default(),
            load: None,
        }
    }

    /// The terrain, to share with worker threads.
    pub fn terrain(&self) -> &Arc<ChunkGenerator> {
        &self.terrain
    }

    /// The source's random. A caller that makes a chunk's terrain itself sets this to the state its own random was
    /// left in ([`ChunkGenerator::get_chunk_with`]), as if the terrain had been made here.
    pub fn random_mut(&mut self) -> &mut JavaRandom {
        &mut self.random
    }

    /// The overworld's Konsent sites, with the terrain they are planned from (for WP21's `nearest` and its building
    /// a site at a chosen spot).
    pub fn konsent_sites(&mut self) -> Option<(&mut KonsentSites, &RandomLevelSource)> {
        match &*self.terrain {
            ChunkGenerator::Random(terrain) => Some((&mut self.konsent, terrain)),
            _ => None,
        }
    }

    /// `getChunk(x, z)`: the chunk's terrain from the source's random, finished as b1.7.3 finished it: the overworld,
    /// the sky and flat worlds work out the heightmap and the sky light of each column (`recalcHeightmap`, whose
    /// light requests go to `level`); the Nether leaves both.
    pub fn make_chunk(&mut self, level: &mut Level, x: i32, z: i32) -> Box<LevelChunk> {
        let mut blocks = new_chunk_blocks();
        self.terrain.get_chunk_with(&mut self.scratch, &mut self.random, x, z, &mut blocks);
        let mut chunk = Box::new(LevelChunk::from_blocks(x, z, &blocks[..]));
        if !matches!(*self.terrain, ChunkGenerator::Hell(_)) {
            level.recalc_heightmap_detached(&mut chunk);
        }
        chunk
    }

    /// `ServerChunkCache.create(x, z)` without the cache's bookkeeping: unless the chunk is in already, reads it
    /// ([`Self::load`]) or makes it, puts it in the level, lights its lava (nothing), relights round its faced lights,
    /// loads its block entities, and runs the population rule ([`Self::populate_around`]).
    pub fn create_chunk(&mut self, level: &mut Level, x: i32, z: i32) {
        if level.has_chunk(x, z) {
            return;
        }
        let loaded = self.load.as_mut().and_then(|load| load(level, x, z));
        let chunk = match loaded {
            Some(chunk) => chunk,
            None => self.make_chunk(level, x, z),
        };
        level.insert_chunk(chunk);
        if let Some(chunk) = level.get_chunk_mut(x, z) {
            chunk.light_lava();
        }
        level.relight_faced_lights(x, z);
        level.load_chunk(x, z);
        self.populate_around(level, x, z);
    }

    /// The population rule, run after chunk (x, z) came in: each of (x, z), (x − 1, z), (x, z − 1) and
    /// (x − 1, z − 1), in that order, is populated if it is loaded, not populated, and has its east, south and
    /// south-east neighbours loaded. Java's tests, repeats included.
    pub fn populate_around(&mut self, level: &mut Level, x: i32, z: i32) {
        let populated = |level: &Level, x: i32, z: i32| level.get_chunk(x, z).is_none_or(|c| c.terrain_populated);
        if !populated(level, x, z)
            && level.has_chunk(x + 1, z + 1)
            && level.has_chunk(x, z + 1)
            && level.has_chunk(x + 1, z)
        {
            self.populate(level, x, z);
        }
        if level.has_chunk(x - 1, z)
            && !populated(level, x - 1, z)
            && level.has_chunk(x - 1, z + 1)
            && level.has_chunk(x, z + 1)
            && level.has_chunk(x - 1, z)
        {
            self.populate(level, x - 1, z);
        }
        if level.has_chunk(x, z - 1)
            && !populated(level, x, z - 1)
            && level.has_chunk(x + 1, z - 1)
            && level.has_chunk(x, z - 1)
            && level.has_chunk(x + 1, z)
        {
            self.populate(level, x, z - 1);
        }
        if level.has_chunk(x - 1, z - 1)
            && !populated(level, x - 1, z - 1)
            && level.has_chunk(x - 1, z - 1)
            && level.has_chunk(x, z - 1)
            && level.has_chunk(x - 1, z)
        {
            self.populate(level, x - 1, z - 1);
        }
    }

    /// `ServerChunkCache.postProcess(x, z)`: populates the chunk unless it is populated already, marking it populated
    /// first, and unsaved after.
    pub fn populate(&mut self, level: &mut Level, x: i32, z: i32) {
        let Some(chunk) = level.get_chunk_mut(x, z) else { return };
        if chunk.terrain_populated {
            return;
        }
        chunk.terrain_populated = true;
        self.post_process(level, x, z);
        if let Some(chunk) = level.get_chunk_mut(x, z) {
            chunk.mark_unsaved();
        }
    }

    /// The level source's `postProcess(x, z)`: places the chunk's features, whatever its state. Callers want
    /// [`Self::populate`].
    pub fn post_process(&mut self, level: &mut Level, x: i32, z: i32) {
        let terrain = Arc::clone(&self.terrain);
        match &*terrain {
            ChunkGenerator::Random(source) => {
                let fields = Fields { forest_noise: &source.forest_noise, biome_source: &source.biome_source };
                self.post_process_sky_or_overworld(level, fields, Some(source), x, z);
            }
            ChunkGenerator::Sky(source) => {
                // The sky's postProcess is the overworld's without the Konsent, with two flowers a chunk in every
                // biome and no grass or dead bushes.
                let fields = Fields { forest_noise: &source.forest_noise, biome_source: &source.biome_source };
                self.post_process_sky_or_overworld(level, fields, None, x, z);
            }
            ChunkGenerator::Hell(_) => self.post_process_hell(level, x, z),
            ChunkGenerator::Flat(_) => {}
        }
    }

    /// What a missing chunk's read does: makes it, with [`MissingChunks::Create`]. `x` and `z` are a block's.
    fn demand_chunk(&mut self, level: &mut Level, x: i32, z: i32) {
        // Level.getTile answers 0 outside ±32,000,000 without asking for a chunk.
        if self.missing_chunks == MissingChunks::Create
            && (-32_000_000..32_000_000).contains(&x)
            && (-32_000_000..32_000_000).contains(&z)
            && !level.has_chunk(x >> 4, z >> 4)
        {
            self.create_chunk(level, x >> 4, z >> 4);
        }
    }

    /// `konsentSites.decorate(x0, z0, x1, z1)`, each site built with this source's chunk demand.
    fn decorate_konsent(&mut self, level: &mut Level, terrain: &RandomLevelSource, x0: i32, z0: i32, x1: i32, z1: i32) {
        let sites = self.konsent.overlapping(terrain, x0, z0, x1, z1);
        for site in sites {
            site.build_with(level, x0, z0, x1, z1, &mut |level, x, z| self.demand_chunk(level, x, z));
        }
    }

    /// `RandomLevelSource.postProcess` (`konsent` is the overworld's terrain) or `SkyLevelSource.postProcess` (`None`).
    fn post_process_sky_or_overworld(
        &mut self,
        level: &mut Level,
        fields: Fields<'_>,
        konsent: Option<&RandomLevelSource>,
        xt: i32,
        zt: i32,
    ) {
        level.block_runtime.sand_insta_fall = true;
        let xo = xt.wrapping_mul(16);
        let zo = zt.wrapping_mul(16);
        let biome_of_chunk = fields.biome_source.get_biome(xo + 16, zo + 16);
        let biome = biome_of_chunk.id;
        let seed = self.seed;
        self.random.set_seed(seed);
        let x_scale = (self.random.next_long() / 2).wrapping_mul(2).wrapping_add(1);
        let z_scale = (self.random.next_long() / 2).wrapping_mul(2).wrapping_add(1);
        self.random.set_seed((xt as i64).wrapping_mul(x_scale).wrapping_add((zt as i64).wrapping_mul(z_scale)) ^ seed);
        if let Some(terrain) = konsent {
            self.decorate_konsent(level, terrain, xo + 8, zo + 8, xo + 23, zo + 23);
        }
        if self.random.next_int_bounded(4) == 0 {
            let x = xo + self.random.next_int_bounded(16) + 8;
            let y = self.random.next_int_bounded(128);
            let z = zo + self.random.next_int_bounded(16) + 8;
            if !self.touches(konsent, x - 8, z - 8, x + 8, z + 8) {
                LakeFeature::new(block::CALM_WATER).place(level, &mut self.random, x, y, z);
            }
        }
        if self.random.next_int_bounded(8) == 0 {
            let x = xo + self.random.next_int_bounded(16) + 8;
            let bound = self.random.next_int_bounded(120) + 8;
            let y = self.random.next_int_bounded(bound);
            let z = zo + self.random.next_int_bounded(16) + 8;
            if (y < 64 || self.random.next_int_bounded(10) == 0) && !self.touches(konsent, x - 8, z - 8, x + 8, z + 8) {
                LakeFeature::new(block::CALM_LAVA).place(level, &mut self.random, x, y, z);
            }
        }
        for _ in 0..8 {
            let x = xo + self.random.next_int_bounded(16) + 8;
            let y = self.random.next_int_bounded(128);
            let z = zo + self.random.next_int_bounded(16) + 8;
            MonsterRoomFeature.place(level, &mut self.random, x, y, z);
        }
        for _ in 0..10 {
            let (x, y, z) = self.spot(xo, zo, 128);
            ClayFeature::new(32).place(level, &mut self.random, x, y, z);
        }
        // Ores: (tile, vein size, tries, height range).
        for (tile, count, tries, height) in [
            (block::DIRT, 32, 20, 128),
            (block::GRAVEL, 32, 10, 128),
            (block::COAL_ORE, 16, 20, 128),
            (block::IRON_ORE, 8, 20, 64),
            (block::GOLD_ORE, 8, 2, 32),
            (block::RED_STONE_ORE, 7, 8, 16),
            (block::EMERALD_ORE, 7, 1, 16),
        ] {
            for _ in 0..tries {
                let (x, y, z) = self.spot(xo, zo, height);
                OreFeature::new(tile, count).place(level, &mut self.random, x, y, z);
            }
        }
        {
            let x = xo + self.random.next_int_bounded(16);
            let y = self.random.next_int_bounded(16) + self.random.next_int_bounded(16);
            let z = zo + self.random.next_int_bounded(16);
            OreFeature::new(block::LAPIS_ORE, 6).place(level, &mut self.random, x, y, z);
        }
        let ss = 0.5;
        let o_for = ((fields.forest_noise.get_value(xo as f64 * ss, zo as f64 * ss) / 8.0
            + self.random.next_double() * 4.0
            + 4.0)
            / 3.0) as i32;
        let mut forests = 0;
        if self.random.next_int_bounded(10) == 0 {
            forests += 1;
        }
        match biome {
            BiomeId::Forest | BiomeId::RainForest | BiomeId::Taiga => forests += o_for + 5,
            BiomeId::SeasonalForest => forests += o_for + 2,
            BiomeId::Desert | BiomeId::Tundra | BiomeId::Plains => forests -= 20,
            _ => {}
        }
        for _ in 0..forests {
            let x = xo + self.random.next_int_bounded(16) + 8;
            let z = zo + self.random.next_int_bounded(16) + 8;
            let mut tree = AnyTree::new(biome_of_chunk.get_tree_feature(&mut self.random));
            tree.init(1.0, 1.0, 1.0);
            if !self.touches(konsent, x - 6, z - 6, x + 6, z + 6) {
                let y = level.get_heightmap(x, z);
                tree.place(level, &mut self.random, x, y, z);
            }
        }
        let flowers = if konsent.is_none() {
            2
        } else {
            match biome {
                BiomeId::Forest | BiomeId::Taiga => 2,
                BiomeId::SeasonalForest => 4,
                BiomeId::Plains => 3,
                _ => 0,
            }
        };
        for _ in 0..flowers {
            let (x, y, z) = self.spot8(xo, zo);
            FlowerFeature::new(block::FLOWER).place(level, &mut self.random, x, y, z);
        }
        if konsent.is_some() {
            let grass_count = match biome {
                BiomeId::Forest | BiomeId::SeasonalForest => 2,
                BiomeId::RainForest | BiomeId::Plains => 10,
                BiomeId::Taiga => 1,
                _ => 0,
            };
            for _ in 0..grass_count {
                let mut type_ = 1;
                if biome == BiomeId::RainForest && self.random.next_int_bounded(3) != 0 {
                    type_ = 2;
                }
                let (x, y, z) = self.spot8(xo, zo);
                TallgrassFeature::new(block::TALLGRASS, type_).place(level, &mut self.random, x, y, z);
            }
            let dead_bushes = if biome == BiomeId::Desert { 2 } else { 0 };
            for _ in 0..dead_bushes {
                let (x, y, z) = self.spot8(xo, zo);
                DeadBushFeature::new(block::DEAD_BUSH).place(level, &mut self.random, x, y, z);
            }
        }
        if self.random.next_int_bounded(2) == 0 {
            let (x, y, z) = self.spot8(xo, zo);
            FlowerFeature::new(block::ROSE).place(level, &mut self.random, x, y, z);
        }
        if self.random.next_int_bounded(4) == 0 {
            let (x, y, z) = self.spot8(xo, zo);
            FlowerFeature::new(block::MUSHROOM1).place(level, &mut self.random, x, y, z);
        }
        if self.random.next_int_bounded(8) == 0 {
            let (x, y, z) = self.spot8(xo, zo);
            FlowerFeature::new(block::MUSHROOM2).place(level, &mut self.random, x, y, z);
        }
        for _ in 0..10 {
            let (x, y, z) = self.spot8(xo, zo);
            ReedsFeature.place(level, &mut self.random, x, y, z);
        }
        if self.random.next_int_bounded(32) == 0 {
            let (x, y, z) = self.spot8(xo, zo);
            PumpkinFeature.place(level, &mut self.random, x, y, z);
        }
        let cacti = if biome == BiomeId::Desert { 10 } else { 0 };
        for _ in 0..cacti {
            let (x, y, z) = self.spot8(xo, zo);
            CactusFeature.place(level, &mut self.random, x, y, z);
        }
        for _ in 0..50 {
            let x = xo + self.random.next_int_bounded(16) + 8;
            let bound = self.random.next_int_bounded(120) + 8;
            let y = self.random.next_int_bounded(bound);
            let z = zo + self.random.next_int_bounded(16) + 8;
            SpringFeature::new(block::WATER).place(level, &mut self.random, x, y, z);
        }
        for _ in 0..20 {
            let x = xo + self.random.next_int_bounded(16) + 8;
            let inner = self.random.next_int_bounded(112) + 8;
            let bound = self.random.next_int_bounded(inner) + 8;
            let y = self.random.next_int_bounded(bound);
            let z = zo + self.random.next_int_bounded(16) + 8;
            SpringFeature::new(block::LAVA).place(level, &mut self.random, x, y, z);
        }
        fields.biome_source.get_temperature_block(&mut self.temperatures, xo + 8, zo + 8, 16, 16);
        for x in xo + 8..xo + 8 + 16 {
            for z in zo + 8..zo + 8 + 16 {
                let xp = x - (xo + 8);
                let zp = z - (zo + 8);
                let y = level.get_top_solid_block(x, z);
                let temp = self.temperatures[(xp * 16 + zp) as usize] - (y - 64) as f64 / 64.0 * 0.3;
                if temp < 0.5
                    && y > 0
                    && y < 128
                    && level.is_empty_tile(x, y, z)
                    && level.get_material(x, y - 1, z).blocks_motion()
                    && *level.get_material(x, y - 1, z) != material::ICE
                {
                    level.set_tile(x, y, z, block::TOP_SNOW);
                }
            }
        }
        level.block_runtime.sand_insta_fall = false;
    }

    /// `konsentSites.touches(...)` in the overworld; the sky has no sites.
    fn touches(&mut self, konsent: Option<&RandomLevelSource>, x0: i32, z0: i32, x1: i32, z1: i32) -> bool {
        match konsent {
            Some(terrain) => self.konsent.touches(terrain, x0, z0, x1, z1),
            None => false,
        }
    }

    /// An ore's or clay's spot: `xo + nextInt(16)`, `nextInt(height)`, `zo + nextInt(16)`, drawn in that order.
    fn spot(&mut self, xo: i32, zo: i32, height: i32) -> (i32, i32, i32) {
        let x = xo + self.random.next_int_bounded(16);
        let y = self.random.next_int_bounded(height);
        let z = zo + self.random.next_int_bounded(16);
        (x, y, z)
    }

    /// A plant's spot: `xo + nextInt(16) + 8`, `nextInt(128)`, `zo + nextInt(16) + 8`, drawn in that order.
    fn spot8(&mut self, xo: i32, zo: i32) -> (i32, i32, i32) {
        let x = xo + self.random.next_int_bounded(16) + 8;
        let y = self.random.next_int_bounded(128);
        let z = zo + self.random.next_int_bounded(16) + 8;
        (x, y, z)
    }

    /// `HellRandomLevelSource.postProcess`: draws on from wherever the source's random was left.
    fn post_process_hell(&mut self, level: &mut Level, x: i32, z: i32) {
        level.block_runtime.sand_insta_fall = true;
        let xo = x.wrapping_mul(16);
        let zo = z.wrapping_mul(16);
        for _ in 0..8 {
            let xx = xo + self.random.next_int_bounded(16) + 8;
            let y = self.random.next_int_bounded(120) + 4;
            let zz = zo + self.random.next_int_bounded(16) + 8;
            HellSpringFeature::new(block::LAVA).place(level, &mut self.random, xx, y, zz);
        }
        let inner = self.random.next_int_bounded(10) + 1;
        let count = self.random.next_int_bounded(inner) + 1;
        for _ in 0..count {
            let xx = xo + self.random.next_int_bounded(16) + 8;
            let y = self.random.next_int_bounded(120) + 4;
            let zz = zo + self.random.next_int_bounded(16) + 8;
            HellFireFeature.place(level, &mut self.random, xx, y, zz);
        }
        let inner = self.random.next_int_bounded(10) + 1;
        let count = self.random.next_int_bounded(inner);
        for _ in 0..count {
            let xx = xo + self.random.next_int_bounded(16) + 8;
            let yy = self.random.next_int_bounded(120) + 4;
            let zz = zo + self.random.next_int_bounded(16) + 8;
            LightGemFeature.place(level, &mut self.random, xx, yy, zz);
        }
        for _ in 0..10 {
            let (xx, yy, zz) = self.spot8(xo, zo);
            HellPortalFeature.place(level, &mut self.random, xx, yy, zz);
        }
        // nextInt(1) is always 0, but it draws.
        if self.random.next_int_bounded(1) == 0 {
            let (xx, y, zz) = self.spot8(xo, zo);
            FlowerFeature::new(block::MUSHROOM1).place(level, &mut self.random, xx, y, zz);
        }
        if self.random.next_int_bounded(1) == 0 {
            let (xx, y, zz) = self.spot8(xo, zo);
            FlowerFeature::new(block::MUSHROOM2).place(level, &mut self.random, xx, y, zz);
        }
        level.block_runtime.sand_insta_fall = false;
    }
}

/// The fields of the overworld's or the sky's source that population reads.
#[derive(Clone, Copy)]
struct Fields<'a> {
    forest_noise: &'a pc_world::synth::PerlinNoise,
    biome_source: &'a pc_world::biome::BiomeSource,
}

impl ChunkSource for LevelGenerator {
    fn has_chunk(&self, _x: i32, _z: i32) -> bool {
        true
    }

    /// The chunk's terrain with its heightmap and column sky light (not in the Nether). Without the level, the light
    /// requests b1.7.3's `recalcHeightmap` made round the chunk are not made; [`LevelGenerator::make_chunk`] makes
    /// them.
    fn get_chunk(&mut self, x: i32, z: i32) -> Box<LevelChunk> {
        let mut blocks = new_chunk_blocks();
        self.terrain.get_chunk_with(&mut self.scratch, &mut self.random, x, z, &mut blocks);
        let mut chunk = Box::new(LevelChunk::from_blocks(x, z, &blocks[..]));
        if !matches!(*self.terrain, ChunkGenerator::Hell(_)) {
            chunk.recalc_heightmap_columns(false);
            chunk.unsaved = true;
        }
        chunk
    }

    fn post_process(&mut self, level: &mut Level, x: i32, z: i32) {
        LevelGenerator::post_process(self, level, x, z);
    }

    fn gather_stats(&self) -> String {
        "RandomLevelSource".to_string()
    }
}
