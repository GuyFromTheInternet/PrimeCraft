//! `world.level.tile.ClayTile`: clay, which drops four clay balls.

use super::{Block, BlockProps};
use crate::material;
use crate::ids::item;
use pc_core::JavaRandom;

pub struct ClayBlock {
    props: BlockProps,
}

impl ClayBlock {
    pub fn new(id: i32) -> Self {
        ClayBlock { props: BlockProps::new(id, &material::CLAY, true) }
    }
}

impl Block for ClayBlock {
    block_props!();

    fn get_resource(&self, _data: i32, _random: &mut JavaRandom) -> i32 {
        item::CLAY
    }

    fn get_resource_count(&self, _random: &mut JavaRandom) -> i32 {
        4
    }
}
