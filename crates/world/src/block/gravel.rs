//! `world.level.tile.GravelTile`: gravel, a `SandTile` that sometimes drops flint (WP05).

use super::sand::{SAND_TICK_DELAY, sand_props};
use super::{Block, BlockProps};

pub struct GravelBlock {
    props: BlockProps,
}

impl GravelBlock {
    pub fn new(id: i32) -> Self {
        GravelBlock { props: sand_props(id) }
    }
}

impl Block for GravelBlock {
    block_props!();

    fn get_tick_delay(&self) -> i32 {
        SAND_TICK_DELAY
    }
}
