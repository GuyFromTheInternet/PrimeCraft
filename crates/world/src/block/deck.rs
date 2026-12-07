//! `world.level.tile.DeckTile` (PrimeCraft): deck boards, a thin floor raised to just above half a block.

use super::{Block, BlockProps};
use crate::material;

/// `DeckTile.BOTTOM` and `TOP`.
pub const BOTTOM: f32 = 0.5625;
pub const TOP: f32 = 0.6875;

pub struct DeckBlock {
    props: BlockProps,
}

impl DeckBlock {
    pub fn new(id: i32) -> Self {
        DeckBlock { props: BlockProps::new(id, &material::WOOD, false).set_shape(0.0, BOTTOM, 0.0, 1.0, TOP, 1.0) }
    }
}

impl Block for DeckBlock {
    block_props!();

    fn is_solid_render(&self) -> bool {
        false
    }

    fn is_cube_shaped(&self) -> bool {
        false
    }
}
