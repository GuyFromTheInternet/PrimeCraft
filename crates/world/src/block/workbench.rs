//! `world.level.tile.WorkbenchTile`: the crafting table, which opens the 3x3 crafting grid.

use super::{Block, BlockProps, Icon, blocks};
use crate::material;
use crate::entity::Entity;
use crate::level::Level;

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
        // WP06: player.startCrafting(x, y, z).
        let _ = (player, x, y, z);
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
