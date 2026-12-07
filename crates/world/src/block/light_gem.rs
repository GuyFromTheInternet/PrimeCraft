//! `world.level.tile.LightGemTile`: glowstone, which drops two to four glowstone dust.

use super::{Block, BlockProps};
use crate::material::Material;
use crate::ids::item;
use pc_core::JavaRandom;

pub struct LightGemBlock {
    props: BlockProps,
}

impl LightGemBlock {
    pub fn new(id: i32, material: &'static Material) -> Self {
        LightGemBlock { props: BlockProps::new(id, material, true) }
    }
}

impl Block for LightGemBlock {
    block_props!();

    fn get_resource_count(&self, random: &mut JavaRandom) -> i32 {
        2 + random.next_int_bounded(3)
    }

    fn get_resource(&self, _data: i32, _random: &mut JavaRandom) -> i32 {
        item::YELLOW_DUST
    }
}
