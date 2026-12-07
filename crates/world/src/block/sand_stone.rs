//! `world.level.tile.SandStoneTile`: sandstone, with its own top and bottom.

use super::{Block, BlockProps, Icon};
use crate::material;

pub struct SandStoneBlock {
    props: BlockProps,
}

impl SandStoneBlock {
    pub fn new(id: i32) -> Self {
        SandStoneBlock { props: BlockProps::new(id, &material::STONE, true) }
    }
}

impl Block for SandStoneBlock {
    block_props!();

    fn get_texture(&self, face: i32) -> Icon {
        if face == 1 {
            Icon::new("sandstone_top")
        } else if face == 0 {
            Icon::new("sandstone_bottom")
        } else {
            Icon::new("sandstone_normal")
        }
    }
}
