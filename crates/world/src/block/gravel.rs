//! `world.level.tile.GravelTile`: gravel, a `SandTile` (it falls) that drops flint one time in ten.

use super::sand::{sand_methods, sand_props};
use super::{Block, BlockProps};
use crate::ids::item;
use pc_core::JavaRandom;

pub struct GravelBlock {
    props: BlockProps,
}

impl GravelBlock {
    pub fn new(id: i32) -> Self {
        GravelBlock { props: sand_props(id) }
    }
}

impl Block for GravelBlock {
    block_props!();
    sand_methods!();

    fn get_resource(&self, _data: i32, random: &mut JavaRandom) -> i32 {
        if random.next_int_bounded(10) == 0 { item::FLINT } else { self.props.id }
    }

}
