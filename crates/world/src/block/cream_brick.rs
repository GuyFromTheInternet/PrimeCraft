//! `world.level.tile.CreamBrickTile` (PrimeCraft): cream bricks, with a banded variant (data 1) on the sides.

use super::{Block, BlockProps, Icon};
use crate::material;

pub struct CreamBrickBlock {
    props: BlockProps,
}

impl CreamBrickBlock {
    pub fn new(id: i32) -> Self {
        CreamBrickBlock { props: BlockProps::new(id, &material::STONE, true) }
    }
}

impl Block for CreamBrickBlock {
    block_props!();

    fn get_texture_data(&self, face: i32, data: i32) -> Icon {
        if data == 1 && face >= 2 { Icon::new("brick_cream_band") } else { self.props.icon() }
    }
}
