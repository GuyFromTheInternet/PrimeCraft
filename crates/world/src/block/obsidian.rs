//! `world.level.tile.ObsidianTile`: obsidian, a `StoneTile` that drops itself.

use super::{Block, BlockProps};
use crate::material;
use crate::ids::block as tile;
use pc_core::JavaRandom;

pub struct ObsidianBlock {
    props: BlockProps,
}

impl ObsidianBlock {
    pub fn new(id: i32) -> Self {
        ObsidianBlock { props: BlockProps::new(id, &material::STONE, true) }
    }
}

impl Block for ObsidianBlock {
    block_props!();

    fn get_resource_count(&self, _random: &mut JavaRandom) -> i32 {
        1
    }

    fn get_resource(&self, _data: i32, _random: &mut JavaRandom) -> i32 {
        tile::OBSIDIAN
    }
}
