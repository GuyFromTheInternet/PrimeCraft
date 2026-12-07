//! `world.level.tile.StoneTile`: stone. Its drop (cobblestone) is WP05's.

use super::{Block, BlockProps};
use crate::material;

pub struct StoneBlock {
    props: BlockProps,
}

impl StoneBlock {
    pub fn new(id: i32) -> Self {
        StoneBlock { props: BlockProps::new(id, &material::STONE, true) }
    }
}

impl Block for StoneBlock {
    block_props!();
}
