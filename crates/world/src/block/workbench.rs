//! `world.level.tile.WorkbenchTile`: the crafting table, which opens the 3x3 crafting grid.

use super::{Block, BlockProps, Icon, blocks};
use crate::entity::Entity;
use crate::level::Level;
use crate::material;

pub struct WorkbenchBlock {
    props: BlockProps,
}

impl WorkbenchBlock {
    pub fn new(id: i32) -> Self {
        WorkbenchBlock { props: BlockProps::new(id, &material::WOOD, true) }
    }
}

impl Block for WorkbenchBlock {
    block_props!();

    fn use_(&self, level: &mut Level, x: i32, y: i32, z: i32, player: &mut dyn Entity) -> bool {
        if level.is_online {
            return true;
        }
        if let Some(p) = player.as_player_mut() {
            p.start_crafting(level, x, y, z);
        }
        true
    }

    fn get_texture(&self, face: i32) -> Icon {
        if face == 1 {
            Icon::new("crafting_table_top")
        } else if face == 0 {
            blocks().block(crate::ids::block::WOOD).get_texture(0)
        } else if face != 2 && face != 4 {
            Icon::new("crafting_table_side")
        } else {
            Icon::new("crafting_table_front")
        }
    }
}
