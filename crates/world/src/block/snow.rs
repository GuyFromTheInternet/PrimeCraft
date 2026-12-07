//! `world.level.tile.SnowTile`: the snow block, which drops four snowballs and melts in block light over 11.

use super::{Block, BlockProps};
use crate::material;
use crate::ids::item;
use crate::level::Level;
use crate::light::LightLayer;
use pc_core::JavaRandom;

pub struct SnowBlock {
    props: BlockProps,
}

impl SnowBlock {
    pub fn new(id: i32) -> Self {
        SnowBlock { props: BlockProps::new(id, &material::SNOW, true).set_ticking(true) }
    }
}

impl Block for SnowBlock {
    block_props!();

    fn get_resource(&self, _data: i32, _random: &mut JavaRandom) -> i32 {
        item::SNOW_BALL
    }

    fn get_resource_count(&self, _random: &mut JavaRandom) -> i32 {
        4
    }

    fn tick(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        if level.get_brightness_layer(LightLayer::Block, x, y, z) > 11 {
            let data = level.get_data(x, y, z);
            self.spawn_resources(level, x, y, z, data);
            level.set_tile(x, y, z, 0);
        }
    }
}
