//! `world.level.tile.SandTile`: sand, which falls (WP05). `SandTile.instaFall` lives in the level's
//! [`crate::level::BlockRuntime`].

use super::{Block, BlockProps};
use crate::material;

pub struct SandBlock {
    props: BlockProps,
}

impl SandBlock {
    pub fn new(id: i32) -> Self {
        SandBlock { props: sand_props(id) }
    }
}

/// The `SandTile` constructor, for it and gravel.
pub fn sand_props(id: i32) -> BlockProps {
    BlockProps::new(id, &material::SAND, true)
}

/// `SandTile.getTickDelay`.
pub const SAND_TICK_DELAY: i32 = 3;

impl Block for SandBlock {
    block_props!();

    fn get_tick_delay(&self) -> i32 {
        SAND_TICK_DELAY
    }
}

/// `SandTile.isFree`: whether a falling block falls through what is here: air, fire, water or lava.
pub fn is_free(level: &crate::level::Level, x: i32, y: i32, z: i32) -> bool {
    let t = level.get_tile(x, y, z);
    if t == 0 || t == crate::ids::block::FIRE {
        return true;
    }
    let material = super::blocks().block(t).props().material;
    material == &material::WATER || material == &material::LAVA
}
