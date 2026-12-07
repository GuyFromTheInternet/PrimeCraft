//! `world.level.tile.SnowTile`: the snow block, which ticks to melt (WP05).

use super::{Block, BlockProps};
use crate::material;

pub struct SnowBlock {
    props: BlockProps,
}

impl SnowBlock {
    pub fn new(id: i32) -> Self {
        SnowBlock { props: BlockProps::new(id, &material::SNOW, true).set_ticking(true) }
    }
}

impl Block for SnowBlock {
    block_props!();
}
