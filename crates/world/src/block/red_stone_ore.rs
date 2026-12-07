//! `world.level.tile.RedStoneOreTile`: redstone ore, which lights up when touched (WP05) and ticks while lit.

use super::{Block, BlockProps};
use crate::material;

pub struct RedStoneOreBlock {
    props: BlockProps,
    lit: bool,
}

impl RedStoneOreBlock {
    pub fn new(id: i32, lit: bool) -> Self {
        let mut props = BlockProps::new(id, &material::STONE, true);
        if lit {
            props = props.set_ticking(true);
        }
        RedStoneOreBlock { props, lit }
    }

    pub fn is_lit(&self) -> bool {
        self.lit
    }
}

impl Block for RedStoneOreBlock {
    block_props!();

    fn get_tick_delay(&self) -> i32 {
        30
    }
}
