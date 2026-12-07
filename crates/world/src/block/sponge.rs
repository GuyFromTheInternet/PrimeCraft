//! `world.level.tile.Sponge`: the sponge, which does nothing in b1.7.3.

use super::{Block, BlockProps};
use crate::material;

pub struct SpongeBlock {
    props: BlockProps,
}

impl SpongeBlock {
    pub fn new(id: i32) -> Self {
        SpongeBlock { props: BlockProps::new(id, &material::SPONGE, true) }
    }
}

impl Block for SpongeBlock {
    block_props!();
}
