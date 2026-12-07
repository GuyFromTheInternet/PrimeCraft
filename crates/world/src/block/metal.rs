//! `world.level.tile.MetalTile`: the blocks of gold, iron and diamond.

use super::{Block, BlockProps};
use crate::material;

pub struct MetalBlock {
    props: BlockProps,
}

impl MetalBlock {
    pub fn new(id: i32) -> Self {
        MetalBlock { props: BlockProps::new(id, &material::METAL, true) }
    }
}

impl Block for MetalBlock {
    block_props!();
}
