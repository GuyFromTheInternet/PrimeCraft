//! `world.level.LevelSource`: read-only access to blocks, for what draws them and asks their shapes (the renderer's
//! chunk snapshots, WP14's `Region`) as well as the level itself.

use crate::block::blocks;
use crate::block_entity::BlockEntity;
use crate::material::{self, Material};

/// See the module docs. The provided methods are `Level`'s bodies, which every Java implementation shared.
pub trait LevelSource {
    fn get_tile(&self, x: i32, y: i32, z: i32) -> i32;

    fn get_tile_entity(&self, x: i32, y: i32, z: i32) -> Option<&dyn BlockEntity>;

    /// `getBrightness(x, y, z, min)`: the brightness ramp at the light level, at least `min`.
    fn get_brightness_min(&self, x: i32, y: i32, z: i32, min: i32) -> f32;

    /// `getBrightness(x, y, z)`.
    fn get_brightness(&self, x: i32, y: i32, z: i32) -> f32;

    /// PrimeCraft's `getLightColor`: sky and block light packed (see [`crate::light::light_color`]), with at least
    /// `min_block` block light. Half slabs, farmland and stairs take the brightest light above and beside them.
    fn get_light_color(&self, x: i32, y: i32, z: i32, min_block: i32) -> i32;

    fn get_data(&self, x: i32, y: i32, z: i32) -> i32;

    /// Air's material for air, the block's otherwise.
    fn get_material(&self, x: i32, y: i32, z: i32) -> &'static Material {
        let t = self.get_tile(x, y, z);
        if t == 0 {
            &material::AIR
        } else {
            match blocks().get(t) {
                Some(block) => block.material(),
                // Java threw on an id without a block; an unknown id reads as air here.
                None => &material::AIR,
            }
        }
    }

    fn is_solid_render_tile(&self, x: i32, y: i32, z: i32) -> bool {
        blocks().get(self.get_tile(x, y, z)).is_some_and(|b| b.is_solid_render())
    }

    fn is_solid_tile(&self, x: i32, y: i32, z: i32) -> bool {
        blocks().get(self.get_tile(x, y, z)).is_some_and(|b| b.material().is_solid_blocking() && b.is_cube_shaped())
    }

    /// The colour grass takes in a column, from its biome's temperature and downfall through the grass colour map
    /// (`crate::level::colormap`). The level and the renderer's copies answer so; a source without biomes, white.
    fn get_grass_color(&self, x: i32, z: i32) -> i32 {
        let _ = (x, z);
        16777215
    }

    /// The colour leaves take in a column: see [`LevelSource::get_grass_color`].
    fn get_foliage_color(&self, x: i32, z: i32) -> i32 {
        let _ = (x, z);
        16777215
    }
}
