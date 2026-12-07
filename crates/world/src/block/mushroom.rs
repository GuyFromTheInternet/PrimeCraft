//! `world.level.tile.Mushroom`: the brown and red mushrooms. Their spreading is WP05's.

use super::bush::{BUSH_RENDER_SHAPE, bush_props, bush_shape_methods};
use super::{Block, BlockProps};

pub struct MushroomBlock {
    props: BlockProps,
}

impl MushroomBlock {
    pub fn new(id: i32) -> Self {
        let ss = 0.2f32;
        MushroomBlock {
            props: bush_props(id).set_shape(0.5 - ss, 0.0, 0.5 - ss, 0.5 + ss, ss * 2.0, 0.5 + ss).set_ticking(true),
        }
    }
}

impl Block for MushroomBlock {
    block_props!();
    bush_shape_methods!();

    fn get_render_shape(&self) -> i32 {
        BUSH_RENDER_SHAPE
    }
}
