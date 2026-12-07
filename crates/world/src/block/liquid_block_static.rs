//! `world.level.tile.LiquidTileStatic`: still water and lava, which starts flowing when disturbed (WP05). Still lava ticks, to set fires.

use super::liquid::{liquid_methods, liquid_props};
use super::{Block, BlockProps, Icon};
use crate::level::LevelSource;
use crate::material::{self, Material};

pub struct LiquidBlockStatic {
    props: BlockProps,
}

impl LiquidBlockStatic {
    pub fn new(id: i32, material: &'static Material) -> Self {
        let mut props = liquid_props(id, material).set_ticking(false);
        if *material == material::LAVA {
            props = props.set_ticking(true);
        }
        LiquidBlockStatic { props }
    }
}

impl Block for LiquidBlockStatic {
    block_props!();
    liquid_methods!();
}
