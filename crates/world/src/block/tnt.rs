//! `world.level.tile.TntTile`: TNT. Priming and exploding are WP05's.

use super::{Block, BlockProps, Icon};
use crate::material;

pub struct TntBlock {
    props: BlockProps,
}

impl TntBlock {
    pub fn new(id: i32) -> Self {
        TntBlock { props: BlockProps::new(id, &material::EXPLOSIVE, true) }
    }
}

impl Block for TntBlock {
    block_props!();

    fn get_texture(&self, face: i32) -> Icon {
        if face == 0 {
            Icon::new("tnt_bottom")
        } else if face == 1 {
            Icon::new("tnt_top")
        } else {
            Icon::new("tnt_side")
        }
    }
}
