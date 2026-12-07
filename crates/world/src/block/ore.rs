//! `world.level.tile.OreTile`: the ores of gold, iron, coal, lapis and diamond. Coal, diamond and lapis drop their
//! item (lapis four to eight blue dye); gold and iron drop themselves.

use super::{Block, BlockProps};
use crate::material;
use crate::ids::{block as tile, item};
use pc_core::JavaRandom;

pub struct OreBlock {
    props: BlockProps,
}

impl OreBlock {
    pub fn new(id: i32) -> Self {
        OreBlock { props: BlockProps::new(id, &material::STONE, true) }
    }
}

impl Block for OreBlock {
    block_props!();

    fn get_resource(&self, _data: i32, _random: &mut JavaRandom) -> i32 {
        let id = self.props.id;
        if id == tile::COAL_ORE {
            item::COAL
        } else if id == tile::EMERALD_ORE {
            item::EMERALD
        } else if id == tile::LAPIS_ORE {
            item::DYE_POWDER
        } else {
            id
        }
    }

    fn get_resource_count(&self, random: &mut JavaRandom) -> i32 {
        if self.props.id == tile::LAPIS_ORE { 4 + random.next_int_bounded(5) } else { 1 }
    }

    fn get_spawn_resources_aux_value(&self, _data: i32) -> i32 {
        if self.props.id == tile::LAPIS_ORE { 4 } else { 0 }
    }
}
