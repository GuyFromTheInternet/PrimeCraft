//! `world.level.tile.StoneTile`: stone, which drops cobblestone.

use super::{Block, BlockProps};
use crate::material;
use crate::ids::block as tile;
use pc_core::JavaRandom;

pub struct StoneBlock {
    props: BlockProps,
}

impl StoneBlock {
    pub fn new(id: i32) -> Self {
        StoneBlock { props: BlockProps::new(id, &material::STONE, true) }
    }
}

impl Block for StoneBlock {
    block_props!();

    fn get_resource(&self, _data: i32, _random: &mut JavaRandom) -> i32 {
        tile::STONE_BRICK
    }
}
