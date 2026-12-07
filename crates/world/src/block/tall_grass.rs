//! `world.level.tile.TallGrass`: tall grass, ferns and the dead shrub, tinted by the grass colour at a jittered
//! place.

use super::bush::{BUSH_RENDER_SHAPE, bush_may_place_on, bush_methods, bush_props, bush_shape_methods};
use crate::ids::item;
use pc_core::JavaRandom;
use super::{Block, BlockProps, Icon};
use crate::level::LevelSource;

pub struct TallGrassBlock {
    props: BlockProps,
}

impl TallGrassBlock {
    pub fn new(id: i32) -> Self {
        let ss = 0.4f32;
        TallGrassBlock { props: bush_props(id).set_shape(0.5 - ss, 0.0, 0.5 - ss, 0.5 + ss, 0.8, 0.5 + ss) }
    }
}

impl Block for TallGrassBlock {
    block_props!();
    bush_shape_methods!();
    bush_methods!(bush_may_place_on);

    /// Seeds one time in eight.
    fn get_resource(&self, _data: i32, random: &mut JavaRandom) -> i32 {
        if random.next_int_bounded(8) == 0 { item::SEEDS } else { -1 }
    }

    fn get_render_shape(&self) -> i32 {
        BUSH_RENDER_SHAPE
    }

    fn get_texture(&self, _face: i32) -> Icon {
        Icon::new("tallgrass")
    }

    fn get_texture_data(&self, _face: i32, data: i32) -> Icon {
        if data == 1 {
            Icon::new("tallgrass")
        } else if data == 2 {
            Icon::new("fern")
        } else if data == 0 {
            Icon::new("deadbush")
        } else {
            Icon::new("tallgrass")
        }
    }

    /// The grass colour of a place up to 31 blocks away, picked by a hash of the position. The hash starts in int
    /// arithmetic (wrapping) and goes on in long, as in Java.
    fn get_color_at(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> i32 {
        let data = level.get_data(x, y, z);
        if data == 0 {
            return 16777215;
        }
        let mut seed = x.wrapping_mul(3129871).wrapping_add(z.wrapping_mul(6129781)).wrapping_add(y) as i64;
        seed = seed.wrapping_mul(seed).wrapping_mul(42317861).wrapping_add(seed.wrapping_mul(11));
        let x = (x as i64 + (seed >> 14 & 31)) as i32;
        let z = (z as i64 + (seed >> 24 & 31)) as i32;
        level.get_grass_color(x, z)
    }
}
