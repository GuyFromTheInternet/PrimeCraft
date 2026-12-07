//! `world.level.tile.ClayTile`: clay. Its drop (clay balls) is WP05's.

use super::{Block, BlockProps};
use crate::material;

pub struct ClayBlock {
    props: BlockProps,
}

impl ClayBlock {
    pub fn new(id: i32) -> Self {
        ClayBlock { props: BlockProps::new(id, &material::CLAY, true) }
    }
}

impl Block for ClayBlock {
    block_props!();
}
