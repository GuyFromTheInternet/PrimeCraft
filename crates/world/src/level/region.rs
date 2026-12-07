//! `world.level.Region`: a view of the chunks of a level that cover a box, answering what drawing blocks asks of the
//! world. The renderer builds sections from its own copies (`pc_render::terrain::section_snapshot`), which answer as
//! this does; a region is the plain way, kept for the checks that compare the two.

use std::cell::Cell;

use crate::biome::BiomeSource;
use crate::block::blocks;
use crate::block_entity::BlockEntity;
use crate::chunk::LevelChunk;
use crate::level::colormap;
use crate::level::{Level, LevelSource};
use crate::light::light_color;
use crate::light::light_layer::LightLayer;

const fn in_world(x: i32, z: i32) -> bool {
    x >= -32000000 && z >= -32000000 && x < 32000000 && z <= 32000000
}

/// See the module docs. Java threw on a position outside the region's chunks for everything but blocks; here such a
/// position reads as a missing chunk does: air in the dark.
pub struct Region<'a> {
    level: &'a Level,
    xc1: i32,
    zc1: i32,
    width: i32,
    depth: i32,
    /// The chunks by `(xc - xc1) * depth + (zc - zc1)`; a missing one is Java's empty chunk.
    chunks: Vec<Option<&'a LevelChunk>>,
    /// Java's static `LevelChunk.touchedSky`: whether anything read sky light above none.
    touched_sky: Cell<bool>,
}

impl<'a> Region<'a> {
    /// `new Region(level, x1, y1, z1, x2, y2, z2)`: the chunks holding blocks x1 to x2 and z1 to z2.
    pub fn new(level: &'a Level, x1: i32, _y1: i32, z1: i32, x2: i32, _y2: i32, z2: i32) -> Self {
        let xc1 = x1 >> 4;
        let zc1 = z1 >> 4;
        let width = (x2 >> 4) - xc1 + 1;
        let depth = (z2 >> 4) - zc1 + 1;
        let mut chunks = Vec::with_capacity((width.max(0) * depth.max(0)) as usize);
        for xc in xc1..xc1 + width {
            for zc in zc1..zc1 + depth {
                chunks.push(level.get_chunk(xc, zc));
            }
        }
        Self { level, xc1, zc1, width, depth, chunks, touched_sky: Cell::new(false) }
    }

    /// Whether anything read sky light above none since the region was made, or since [`Region::clear_touched_sky`].
    pub fn touched_sky(&self) -> bool {
        self.touched_sky.get()
    }

    pub fn clear_touched_sky(&self) {
        self.touched_sky.set(false);
    }

    pub fn get_biome_source(&self) -> &'a BiomeSource {
        self.level.get_biome_source()
    }

    fn chunk(&self, x: i32, z: i32) -> Option<&'a LevelChunk> {
        let xc = (x >> 4) - self.xc1;
        let zc = (z >> 4) - self.zc1;
        if xc >= 0 && xc < self.width && zc >= 0 && zc < self.depth {
            self.chunks[(xc * self.depth + zc) as usize]
        } else {
            None
        }
    }

    /// `getRawBrightness(x, y, z)`: the light level, the sky's less its darkening.
    pub fn get_raw_brightness(&self, x: i32, y: i32, z: i32) -> i32 {
        self.get_raw_brightness_propagate(x, y, z, true)
    }

    /// `getRawBrightness(x, y, z, propagate)`: with `propagate`, slabs, farmland and stairs take the brightest light
    /// above and beside them.
    pub fn get_raw_brightness_propagate(&self, x: i32, y: i32, z: i32, propagate: bool) -> i32 {
        if !in_world(x, z) {
            return 15;
        }
        if propagate {
            let id = self.get_tile(x, y, z);
            if light_color::takes_neighbour_light(id) {
                let mut br = self.get_raw_brightness_propagate(x, y + 1, z, false);
                let br1 = self.get_raw_brightness_propagate(x + 1, y, z, false);
                let br2 = self.get_raw_brightness_propagate(x - 1, y, z, false);
                let br3 = self.get_raw_brightness_propagate(x, y, z + 1, false);
                let br4 = self.get_raw_brightness_propagate(x, y, z - 1, false);
                for b in [br1, br2, br3, br4] {
                    if b > br {
                        br = b;
                    }
                }
                return br;
            }
        }
        if y < 0 {
            return 0;
        }
        if y >= 128 {
            return (15 - self.level.sky_darken).max(0);
        }
        match self.chunk(x, z) {
            // As `LevelChunk.getRawBrightness`, which also noted the sky light it read.
            Some(c) => {
                let sky = c.get_brightness(LightLayer::Sky, x & 15, y, z & 15);
                if sky > 0 {
                    self.touched_sky.set(true);
                }
                c.get_raw_brightness(x & 15, y, z & 15, self.level.sky_darken)
            }
            None => 0,
        }
    }

    /// `getRenderLight`: one layer of light at a block as it is drawn. None below the world, open sky above it.
    fn get_render_light(&self, layer: LightLayer, x: i32, y: i32, z: i32) -> i32 {
        if y < 0 {
            return 0;
        }
        if y >= 128 {
            return if layer == LightLayer::Sky { 15 } else { 0 };
        }
        let light = self.chunk(x, z).map_or(0, |c| c.get_brightness(layer, x & 15, y, z & 15));
        if layer == LightLayer::Sky && light > 0 {
            // As getRawBrightness does: a chunk that reads sky light is built again when the sky darkens.
            self.touched_sky.set(true);
        }
        light
    }
}

impl LevelSource for Region<'_> {
    fn get_tile(&self, x: i32, y: i32, z: i32) -> i32 {
        if !(0..128).contains(&y) {
            return 0;
        }
        self.chunk(x, z).map_or(0, |c| c.get_tile(x & 15, y, z & 15))
    }

    fn get_tile_entity(&self, x: i32, y: i32, z: i32) -> Option<&dyn BlockEntity> {
        self.chunk(x, z)?.get_block_entity(x & 15, y, z & 15)
    }

    fn get_brightness_min(&self, x: i32, y: i32, z: i32, min: i32) -> f32 {
        let br = self.get_raw_brightness(x, y, z).max(min);
        self.level.dimension.brightness_ramp[br as usize]
    }

    fn get_brightness(&self, x: i32, y: i32, z: i32) -> f32 {
        self.level.dimension.brightness_ramp[self.get_raw_brightness(x, y, z) as usize]
    }

    fn get_light_color(&self, x: i32, y: i32, z: i32, min_block: i32) -> i32 {
        let (sky, block);
        if !in_world(x, z) {
            sky = 15;
            block = 15;
        } else if light_color::takes_neighbour_light(self.get_tile(x, y, z)) {
            let around = |layer| {
                let a = self.get_render_light(layer, x, y + 1, z).max(self.get_render_light(layer, x + 1, y, z));
                let a = a.max(self.get_render_light(layer, x - 1, y, z).max(self.get_render_light(layer, x, y, z + 1)));
                a.max(self.get_render_light(layer, x, y, z - 1))
            };
            sky = around(LightLayer::Sky);
            block = around(LightLayer::Block);
        } else {
            sky = self.get_render_light(LightLayer::Sky, x, y, z);
            block = self.get_render_light(LightLayer::Block, x, y, z);
        }
        light_color::pack(sky, block.max(min_block))
    }

    fn get_data(&self, x: i32, y: i32, z: i32) -> i32 {
        if !(0..128).contains(&y) {
            return 0;
        }
        self.chunk(x, z).map_or(0, |c| c.get_data(x & 15, y, z & 15))
    }

    /// Unlike the level's, by whether the material stops movement, not whether it is solid and buildable on.
    fn is_solid_tile(&self, x: i32, y: i32, z: i32) -> bool {
        blocks().get(self.get_tile(x, y, z)).is_some_and(|b| b.material().blocks_motion() && b.is_cube_shaped())
    }

    fn get_grass_color(&self, x: i32, z: i32) -> i32 {
        let s = self.level.get_biome_source().sample(x, z);
        colormap::GRASS.get(s.temperature, s.downfall)
    }

    fn get_foliage_color(&self, x: i32, z: i32) -> i32 {
        let s = self.level.get_biome_source().sample(x, z);
        colormap::FOLIAGE.get(s.temperature, s.downfall)
    }
}
