//! `world.level.tile.ObsidianTile`: obsidian, a `StoneTile` that drops itself (WP05).

use super::{Block, BlockProps};
use crate::material;

pub struct ObsidianBlock {
    props: BlockProps,
}

impl ObsidianBlock {
    pub fn new(id: i32) -> Self {
        ObsidianBlock { props: BlockProps::new(id, &material::STONE, true) }
    }
}

impl Block for ObsidianBlock {
    block_props!();
}
