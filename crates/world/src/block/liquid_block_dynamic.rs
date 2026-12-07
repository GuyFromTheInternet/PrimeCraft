//! `world.level.tile.LiquidTileDynamic`: flowing water and lava. Spreading is WP05's; its scratch arrays are the level's.

use super::liquid::{liquid_methods, liquid_props};
use super::{Block, BlockProps, Icon};
use crate::level::LevelSource;
use crate::material::Material;

pub struct LiquidBlockDynamic {
    props: BlockProps,
}

impl LiquidBlockDynamic {
    pub fn new(id: i32, material: &'static Material) -> Self {
        let props = liquid_props(id, material);
        LiquidBlockDynamic { props }
    }
}

impl Block for LiquidBlockDynamic {
    block_props!();
    liquid_methods!();
}
