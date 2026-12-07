//! `world.level.tile.OreTile`: the ores of gold, iron, coal, lapis and diamond. Their drops are WP05's.

use super::{Block, BlockProps};
use crate::material;

pub struct OreBlock {
    props: BlockProps,
}

impl OreBlock {
    pub fn new(id: i32) -> Self {
        OreBlock { props: BlockProps::new(id, &material::STONE, true) }
    }
}

impl Block for OreBlock {
    block_props!();
}
