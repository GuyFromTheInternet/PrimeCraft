//! `world.level.tile.DeadBush`: the dead bush of deserts.

use super::bush::{BUSH_RENDER_SHAPE, bush_methods, bush_props, bush_shape_methods};
use super::{Block, BlockProps, Icon};
use crate::ids::block as tile;
use pc_core::JavaRandom;

pub struct DeadBushBlock {
    props: BlockProps,
}

impl DeadBushBlock {
    pub fn new(id: i32) -> Self {
        let ss = 0.4f32;
        DeadBushBlock { props: bush_props(id).set_shape(0.5 - ss, 0.0, 0.5 - ss, 0.5 + ss, 0.8, 0.5 + ss) }
    }
}

impl Block for DeadBushBlock {
    block_props!();
    bush_shape_methods!();
    bush_methods!(dead_bush_may_place_on);

    /// Nothing: an id of -1 drops nothing.
    fn get_resource(&self, _data: i32, _random: &mut JavaRandom) -> i32 {
        -1
    }

    fn get_render_shape(&self) -> i32 {
        BUSH_RENDER_SHAPE
    }

    fn get_texture_data(&self, _face: i32, _data: i32) -> Icon {
        self.props.icon()
    }
}

/// `DeadBush.mayPlaceOn`: sand.
fn dead_bush_may_place_on(tile: i32) -> bool {
    tile == tile::SAND
}
