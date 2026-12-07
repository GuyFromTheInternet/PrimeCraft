//! `world.level.tile.HellStoneTile`: netherrack.

use super::{Block, BlockProps};
use crate::material;

pub struct HellStoneBlock {
    props: BlockProps,
}

impl HellStoneBlock {
    pub fn new(id: i32) -> Self {
        HellStoneBlock { props: BlockProps::new(id, &material::STONE, true) }
    }
}

impl Block for HellStoneBlock {
    block_props!();
}
