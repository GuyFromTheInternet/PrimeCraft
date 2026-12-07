//! `world.level.tile.DispenserTile`: the dispenser, facing its data. Its random lives in the level's
//! [`crate::level::BlockRuntime`]; dispensing is WP05's.

use super::entity::{entity_tile_methods, entity_tile_props};
use super::{Block, BlockProps, Icon};
use crate::level::LevelSource;
use crate::material;

pub struct DispenserBlock {
    props: BlockProps,
}

const TOP: Icon = Icon::new("furnace_top");
const SIDE: Icon = Icon::new("furnace_side");
const FRONT: Icon = Icon::new("dispenser_front");

impl DispenserBlock {
    pub fn new(id: i32) -> Self {
        DispenserBlock { props: entity_tile_props(id, &material::STONE, true) }
    }
}

impl Block for DispenserBlock {
    block_props!();
    entity_tile_methods!("Trap");

    fn get_tick_delay(&self) -> i32 {
        4
    }

    fn get_texture_at(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32, face: i32) -> Icon {
        if face == 1 || face == 0 {
            return TOP;
        }
        let lock_dir = level.get_data(x, y, z);
        if face != lock_dir { SIDE } else { FRONT }
    }

    fn get_texture(&self, face: i32) -> Icon {
        if face == 1 || face == 0 {
            TOP
        } else if face == 3 {
            FRONT
        } else {
            SIDE
        }
    }
}
