//! `world.level.tile.DirtTile`: dirt.

use super::{Block, BlockProps};
use crate::material;

pub struct DirtBlock {
    props: BlockProps,
}

impl DirtBlock {
    pub fn new(id: i32) -> Self {
        DirtBlock { props: BlockProps::new(id, &material::DIRT, true) }
    }
}

impl Block for DirtBlock {
    block_props!();
}
