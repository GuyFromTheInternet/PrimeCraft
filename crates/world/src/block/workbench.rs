//! `world.level.tile.WorkbenchTile`: the crafting table. Opening it is WP05's.

use super::{Block, BlockProps, Icon, blocks};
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
