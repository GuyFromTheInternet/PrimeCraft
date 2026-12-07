//! `client.renderer.terrain.SectionSnapshot`: a copy of the world round one section (16 blocks cubed, and [`MARGIN`]
//! more on every side), taken on the game thread, for building the section's meshes on another. It answers what the
//! block renderer asks of the world (blocks, their data and light, the colours of grass and leaves) exactly as the
//! world does through a `Region`, but from data of its own, so the world may change meanwhile.
//!
//! Three blocks of margin is as far as building a section looks. A face on the section's edge is lit by the places in
//! front of it and round its corners, a block out, and one of those may be a slab, stairs or farmland, which take the
//! light of the blocks beside them, a block further. A portal decides whether to draw a face by looking from the place
//! in front of it two blocks further on, for the edges of the portal: three out. Anything asked from beyond the copy
//! is counted ([`SectionSnapshot::misses`]) and answered as air in the dark; the tests check that none ever is.
//!
//! With fancy graphics Java switched the leaves themselves (`LeafTile.setFancy`) so that they no longer hid the faces
//! next to them. Blocks here never change, so the copy answers for the leaves instead: it is taken with the fancy
//! setting, and [`LevelSource::is_solid_render_tile`] is false for leaves when it is on.
//!
//! A snapshot is reused: [`SectionSnapshot::capture`] fills it afresh. It is used by one thread at a time.

use super::biome_cache::{BiomeCache, Column};
use pc_world::block::blocks;
use pc_world::block_entity::BlockEntity;
use pc_world::chunk::LevelChunk;
use pc_world::chunk::data_layer;
use pc_world::chunk::section::DEFAULT_SKY_LIGHT;
use pc_world::ids::block as ids;
use pc_world::level::{Level, LevelSource, colormap};
use pc_world::light::light_color;
use std::cell::{Cell, RefCell};
use std::sync::{Arc, OnceLock};

pub const MARGIN: i32 = 3;
/// The copy's size along each side, in blocks.
pub const SIZE: i32 = 16 + 2 * MARGIN;
const CELLS: usize = (SIZE * SIZE * SIZE) as usize;

/// Whether a column is inside the world's border, as b1.7.3 tested it (z may equal the limit).
const fn in_world(x: i32, z: i32) -> bool {
    x >= -32000000 && z >= -32000000 && x < 32000000 && z <= 32000000
}

/// Whether each block id hides the faces next to it, as the blocks say (`Tile.isSolidRender`).
fn solid_render() -> &'static [bool; 256] {
    static TABLE: OnceLock<[bool; 256]> = OnceLock::new();
    TABLE.get_or_init(|| std::array::from_fn(|id| blocks().get(id as i32).is_some_and(|b| b.is_solid_render())))
}

/// See the module docs.
pub struct SectionSnapshot {
    // Each cell's block, data, sky light and block light, by ((x * SIZE) + z) * SIZE + y from the copy's least corner.
    tiles: Box<[u8; CELLS]>,
    data: Box<[u8; CELLS]>,
    sky_light: Box<[u8; CELLS]>,
    block_light: Box<[u8; CELLS]>,
    /// The copy's least corner in the world.
    x0: i32,
    y0: i32,
    z0: i32,
    sky_darken: i32,
    brightness_ramp: [f32; 16],
    fancy: bool,
    /// Whether each block id hides the faces next to it (`isSolidRender`), with the leaves as the fancy setting makes
    /// them: the faces' test asks this six times a block.
    solid_render: [bool; 256],
    biomes: Option<Arc<BiomeCache>>,
    grass: Arc<[i32]>,
    foliage: Arc<[i32]>,
    /// The last chunk of columns asked for its colours, kept for the next block, which is most likely in it too.
    last_column: RefCell<Option<Arc<Column>>>,
    /// Whether anything read sky light above none, as the game's own light reads noted in `LevelChunk.touchedSky`.
    touched_sky: Cell<bool>,
    misses: Cell<u32>,
    /// Where the first read beyond the copy was, for tests to report.
    first_miss: Cell<Option<[i32; 3]>>,
}

impl Default for SectionSnapshot {
    fn default() -> Self {
        Self::new()
    }
}

fn cells() -> Box<[u8; CELLS]> {
    vec![0u8; CELLS].into_boxed_slice().try_into().expect("CELLS bytes")
}

impl SectionSnapshot {
    pub fn new() -> Self {
        Self {
            tiles: cells(),
            data: cells(),
            sky_light: cells(),
            block_light: cells(),
            x0: 0,
            y0: 0,
            z0: 0,
            sky_darken: 0,
            brightness_ramp: [0.0; 16],
            fancy: true,
            solid_render: [false; 256],
            biomes: None,
            grass: Arc::from(&[][..]),
            foliage: Arc::from(&[][..]),
            last_column: RefCell::new(None),
            touched_sky: Cell::new(false),
            misses: Cell::new(0),
            first_miss: Cell::new(None),
        }
    }

    /// Copies the world round the section at section coordinates x, y, z (blocks x * 16 to x * 16 + 15 and so on).
    /// A chunk the level does not have reads as air in the dark, as Java's empty chunk did. `fancy` is the fancy
    /// graphics setting the section is built with (see the module docs).
    pub fn capture(
        &mut self,
        level: &Level,
        section_x: i32,
        section_y: i32,
        section_z: i32,
        biomes: &Arc<BiomeCache>,
        fancy: bool,
    ) {
        self.x0 = (section_x << 4) - MARGIN;
        self.y0 = (section_y << 4) - MARGIN;
        self.z0 = (section_z << 4) - MARGIN;
        self.sky_darken = level.sky_darken;
        self.brightness_ramp = level.dimension.brightness_ramp;
        self.fancy = fancy;
        self.solid_render = *solid_render();
        if fancy {
            self.solid_render[ids::LEAVES as usize] = false;
        }
        if !self.biomes.as_ref().is_some_and(|b| Arc::ptr_eq(b, biomes)) {
            self.biomes = Some(biomes.clone());
        }
        self.grass = colormap::GRASS.pixels();
        self.foliage = colormap::FOLIAGE.pixels();
        *self.last_column.get_mut() = None;
        self.touched_sky.set(false);
        self.misses.set(0);
        self.first_miss.set(None);
        let y_low = self.y0.max(0);
        let y_high = (self.y0 + SIZE).min(128);
        for cx in self.x0 >> 4..=(self.x0 + SIZE - 1) >> 4 {
            for cz in self.z0 >> 4..=(self.z0 + SIZE - 1) >> 4 {
                let chunk = level.get_chunk(cx, cz);
                let xa = self.x0.max(cx << 4);
                let xb = (self.x0 + SIZE).min((cx << 4) + 16);
                let za = self.z0.max(cz << 4);
                let zb = (self.z0 + SIZE).min((cz << 4) + 16);
                self.copy(chunk, xa, xb, za, zb, y_low, y_high);
            }
        }
    }

    /// Copies the columns x in [xa, xb), z in [za, zb) of a chunk, heights [ya, yb), into the copy.
    #[allow(clippy::too_many_arguments)]
    fn copy(&mut self, chunk: Option<&LevelChunk>, xa: i32, xb: i32, za: i32, zb: i32, ya: i32, yb: i32) {
        if yb <= ya {
            return;
        }
        for x in xa..xb {
            for z in za..zb {
                // The copy's index of the column's cell at height y is column + y.
                let column = ((x - self.x0) * SIZE + (z - self.z0)) * SIZE - self.y0;
                let Some(chunk) = chunk else {
                    // A missing chunk (outside the loaded area) is nothing but air in the dark.
                    let range = (column + ya) as usize..(column + yb) as usize;
                    self.tiles[range.clone()].fill(0);
                    self.data[range.clone()].fill(0);
                    self.sky_light[range.clone()].fill(0);
                    self.block_light[range].fill(0);
                    continue;
                };
                let mut y = ya;
                while y < yb {
                    // A run of heights within one of the chunk's sections.
                    let end = ((y | 15) + 1).min(yb);
                    match chunk.section((y >> 4) as usize) {
                        Some(s) => {
                            for yy in y..end {
                                let i = data_layer::index(x & 15, yy, z & 15);
                                let at = (column + yy) as usize;
                                self.tiles[at] = s.get_block_index(i) as u8;
                                self.data[at] = s.data.get_index(i) as u8;
                                self.sky_light[at] = s.sky_light.get_index(i) as u8;
                                self.block_light[at] = s.block_light.get_index(i) as u8;
                            }
                        }
                        None => {
                            // A section the chunk does not keep: air, data 0, open sky, no block light.
                            let range = (column + y) as usize..(column + end) as usize;
                            self.tiles[range.clone()].fill(0);
                            self.data[range.clone()].fill(0);
                            self.sky_light[range.clone()].fill(DEFAULT_SKY_LIGHT);
                            self.block_light[range].fill(0);
                        }
                    }
                    y = end;
                }
            }
        }
    }

    /// The copy's index of a block, or `None` (counted as a miss) if it is not in the copy.
    #[inline]
    fn index(&self, x: i32, y: i32, z: i32) -> Option<usize> {
        let lx = x.wrapping_sub(self.x0);
        let ly = y.wrapping_sub(self.y0);
        let lz = z.wrapping_sub(self.z0);
        if !(0..SIZE).contains(&lx) || !(0..SIZE).contains(&ly) || !(0..SIZE).contains(&lz) {
            if self.misses.get() == 0 {
                self.first_miss.set(Some([x, y, z]));
            }
            self.misses.set(self.misses.get() + 1);
            return None;
        }
        Some(((lx * SIZE + lz) * SIZE + ly) as usize)
    }

    /// How many times something beyond the copy was asked for since it was taken.
    pub fn misses(&self) -> u32 {
        self.misses.get()
    }

    /// Where the first read beyond the copy was, if there was one.
    pub fn first_miss(&self) -> Option<[i32; 3]> {
        self.first_miss.get()
    }

    /// Whether anything read sky light above none since the copy was taken.
    pub fn touched_sky(&self) -> bool {
        self.touched_sky.get()
    }

    /// The section's own least corner, in blocks.
    pub fn origin(&self) -> [i32; 3] {
        [self.x0 + MARGIN, self.y0 + MARGIN, self.z0 + MARGIN]
    }

    /// Whether the copy was taken with fancy graphics.
    pub fn fancy(&self) -> bool {
        self.fancy
    }

    fn get_raw_brightness(&self, x: i32, y: i32, z: i32, propagate: bool) -> i32 {
        if !in_world(x, z) {
            return 15;
        }
        if propagate && light_color::takes_neighbour_light(self.get_tile(x, y, z)) {
            let mut br = self.get_raw_brightness(x, y + 1, z, false);
            let br1 = self.get_raw_brightness(x + 1, y, z, false);
            let br2 = self.get_raw_brightness(x - 1, y, z, false);
            let br3 = self.get_raw_brightness(x, y, z + 1, false);
            let br4 = self.get_raw_brightness(x, y, z - 1, false);
            for b in [br1, br2, br3, br4] {
                if b > br {
                    br = b;
                }
            }
            return br;
        }
        if y < 0 {
            return 0;
        }
        if y >= 128 {
            return (15 - self.sky_darken).max(0);
        }
        let Some(i) = self.index(x, y, z) else {
            return 0;
        };
        // As LevelChunk.getRawBrightness: the sky's light less the darkening, or the block light if that is more.
        let mut light = self.sky_light[i] as i32;
        if light > 0 {
            self.touched_sky.set(true);
        }
        light -= self.sky_darken;
        let block = self.block_light[i] as i32;
        if block > light { block } else { light }
    }

    /// Sky light as it is drawn: none below the world, open sky above it.
    fn render_sky(&self, x: i32, y: i32, z: i32) -> i32 {
        if y < 0 {
            return 0;
        }
        if y >= 128 {
            return 15;
        }
        let light = self.index(x, y, z).map_or(0, |i| self.sky_light[i] as i32);
        if light > 0 {
            self.touched_sky.set(true);
        }
        light
    }

    /// Block light as it is drawn: none below or above the world.
    fn render_block(&self, x: i32, y: i32, z: i32) -> i32 {
        if !(0..128).contains(&y) {
            return 0;
        }
        self.index(x, y, z).map_or(0, |i| self.block_light[i] as i32)
    }

    /// A column's colour from a colour map by its biome's temperature and downfall, or `None` without a biome cache.
    fn color_at(&self, map: &[i32], x: i32, z: i32) -> Option<i32> {
        let biomes = self.biomes.as_ref()?;
        let mut last = self.last_column.borrow_mut();
        if !last.as_ref().is_some_and(|c| c.chunk_x == x >> 4 && c.chunk_z == z >> 4) {
            *last = Some(biomes.column(x >> 4, z >> 4));
        }
        let c = last.as_ref()?;
        let i = Column::index(x, z);
        Some(colormap::lookup(map, c.temperature[i], c.downfall[i]))
    }

    /// The biome cache the copy reads colours from, if it was captured.
    pub fn biomes(&self) -> Option<&Arc<BiomeCache>> {
        self.biomes.as_ref()
    }
}

impl LevelSource for SectionSnapshot {
    fn get_tile(&self, x: i32, y: i32, z: i32) -> i32 {
        if !(0..128).contains(&y) {
            return 0;
        }
        self.index(x, y, z).map_or(0, |i| self.tiles[i] as i32)
    }

    /// Block entities are drawn by their own renderers, not built into meshes.
    fn get_tile_entity(&self, _x: i32, _y: i32, _z: i32) -> Option<&dyn BlockEntity> {
        None
    }

    fn get_brightness_min(&self, x: i32, y: i32, z: i32, min: i32) -> f32 {
        let br = self.get_raw_brightness(x, y, z, true).max(min);
        self.brightness_ramp[br as usize]
    }

    fn get_brightness(&self, x: i32, y: i32, z: i32) -> f32 {
        self.brightness_ramp[self.get_raw_brightness(x, y, z, true) as usize]
    }

    fn get_light_color(&self, x: i32, y: i32, z: i32, min_block: i32) -> i32 {
        let (sky, block);
        if !in_world(x, z) {
            sky = 15;
            block = 15;
        } else if light_color::takes_neighbour_light(self.get_tile(x, y, z)) {
            let s = self.render_sky(x, y + 1, z).max(self.render_sky(x + 1, y, z));
            let s = s.max(self.render_sky(x - 1, y, z).max(self.render_sky(x, y, z + 1)));
            sky = s.max(self.render_sky(x, y, z - 1));
            let b = self.render_block(x, y + 1, z).max(self.render_block(x + 1, y, z));
            let b = b.max(self.render_block(x - 1, y, z).max(self.render_block(x, y, z + 1)));
            block = b.max(self.render_block(x, y, z - 1));
        } else if !(0..128).contains(&y) {
            sky = self.render_sky(x, y, z);
            block = 0;
        } else {
            // Both lights from one look-up: render_sky and render_block at once.
            (sky, block) = match self.index(x, y, z) {
                Some(i) => (self.sky_light[i] as i32, self.block_light[i] as i32),
                None => (0, 0),
            };
            if sky > 0 {
                self.touched_sky.set(true);
            }
        }
        light_color::pack(sky, block.max(min_block))
    }

    fn get_data(&self, x: i32, y: i32, z: i32) -> i32 {
        if !(0..128).contains(&y) {
            return 0;
        }
        self.index(x, y, z).map_or(0, |i| self.data[i] as i32)
    }

    fn is_solid_render_tile(&self, x: i32, y: i32, z: i32) -> bool {
        self.solid_render[self.get_tile(x, y, z) as usize & 255]
    }

    fn is_solid_tile(&self, x: i32, y: i32, z: i32) -> bool {
        blocks().get(self.get_tile(x, y, z)).is_some_and(|b| b.material().blocks_motion() && b.is_cube_shaped())
    }

    fn get_grass_color(&self, x: i32, z: i32) -> i32 {
        self.color_at(&self.grass, x, z).unwrap_or(16777215)
    }

    fn get_foliage_color(&self, x: i32, z: i32) -> i32 {
        self.color_at(&self.foliage, x, z).unwrap_or(16777215)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pc_world::biome::BiomeSource;
    use pc_world::dimension::DimensionKind;
    use pc_world::level::LevelInfo;
    use pc_world::light::LightLayer;

    fn level_with(blocks: &[(i32, i32, i32, i32)]) -> Level {
        let mut level = Level::new(LevelInfo::new(42, "test"), DimensionKind::Normal);
        for cx in -1..=1 {
            for cz in -1..=1 {
                level.insert_chunk(Box::new(LevelChunk::new(cx, cz)));
            }
        }
        for &(x, y, z, id) in blocks {
            let c = level.get_chunk_mut(x >> 4, z >> 4).unwrap();
            c.set_block_raw(x & 15, y, z & 15, id);
            c.set_brightness_raw(LightLayer::Block, x & 15, y, z & 15, 7);
            c.set_brightness_raw(LightLayer::Sky, x & 15, y, z & 15, 12);
        }
        level
    }

    #[test]
    fn the_copy_answers_as_the_chunks_do() {
        let level = level_with(&[(0, 0, 0, 1), (15, 17, -1, 3), (-3, 15, 18, 20)]);
        let biomes = Arc::new(BiomeCache::new(BiomeSource::new(42)));
        let mut s = SectionSnapshot::new();
        s.capture(&level, 0, 0, 0, &biomes, true);
        assert_eq!(s.get_tile(0, 0, 0), 1);
        assert_eq!(s.get_tile(15, 17, -1), 3);
        assert_eq!(s.get_tile(-3, 15, 18), 20);
        assert_eq!(s.get_light_color(0, 0, 0, 0), light_color::pack(12, 7));
        assert_eq!(s.get_light_color(-3, 15, 18, 0), light_color::pack(12, 7));
        assert_eq!(s.misses(), 0);
        // Below the world is dark and above is open sky; neither is a miss.
        assert_eq!(s.get_light_color(5, -1, 5, 0), light_color::pack(0, 0));
        assert_eq!(s.get_tile(5, 200, 5), 0);
        assert_eq!(s.misses(), 0);
        assert!(s.touched_sky());
        // Beyond the copy.
        assert_eq!(s.get_tile(-4, 5, 5), 0);
        assert_eq!(s.misses(), 1);
        assert_eq!(s.first_miss(), Some([-4, 5, 5]));
    }

    #[test]
    fn a_missing_chunk_is_air_in_the_dark() {
        let mut level = level_with(&[(-1, 20, 3, 1), (1, 20, 3, 1)]);
        level.remove_chunk(-1, 0);
        let biomes = Arc::new(BiomeCache::new(BiomeSource::new(42)));
        let mut s = SectionSnapshot::new();
        s.capture(&level, 0, 1, 0, &biomes, true);
        assert_eq!(s.get_tile(-1, 20, 3), 0);
        assert_eq!(s.get_light_color(-1, 20, 3, 0), 0);
        assert_eq!(s.get_tile(1, 20, 3), 1);
        assert_eq!(s.get_light_color(1, 20, 3, 0), light_color::pack(12, 7));
    }

    #[test]
    fn fancy_leaves_hide_nothing() {
        let level = level_with(&[(1, 1, 1, ids::LEAVES)]);
        let biomes = Arc::new(BiomeCache::new(BiomeSource::new(42)));
        let mut s = SectionSnapshot::new();
        s.capture(&level, 0, 0, 0, &biomes, true);
        assert!(!s.is_solid_render_tile(1, 1, 1));
        s.capture(&level, 0, 0, 0, &biomes, false);
        assert!(s.is_solid_render_tile(1, 1, 1));
    }
}
