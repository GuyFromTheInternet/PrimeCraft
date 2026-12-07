//! `world.level.tile.FurnaceTile`: the furnace, unlit and lit, facing its data. A lit furnace's light comes out of
//! its fire only (PrimeCraft's faced light). Its random and `noDrop` live in the level's
//! [`crate::level::BlockRuntime`]; smelting is WP05's.

use super::entity::{entity_tile_methods, entity_tile_props};
use super::{Block, BlockProps, Icon};
use crate::level::LevelSource;
use crate::material;

pub struct FurnaceBlock {
    props: BlockProps,
    lit: bool,
}

const TOP: Icon = Icon::new("furnace_top");
const SIDE: Icon = Icon::new("furnace_side");
const FRONT_OFF: Icon = Icon::new("furnace_front_off");

impl FurnaceBlock {
    pub fn new(id: i32, lit: bool) -> Self {
        FurnaceBlock { props: entity_tile_props(id, &material::STONE, true).faced_light(lit), lit }
    }

    pub fn is_lit(&self) -> bool {
        self.lit
    }

    /// `iconFront`.
    fn icon_front(&self) -> Icon {
        if self.lit { Icon::new("furnace_front_on") } else { FRONT_OFF }
    }
}

impl Block for FurnaceBlock {
    block_props!();
    entity_tile_methods!("Furnace");

    fn get_texture_at(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32, face: i32) -> Icon {
        if face == 1 || face == 0 {
            TOP
        } else {
            let lock_dir = level.get_data(x, y, z);
            if face != lock_dir { SIDE } else { self.icon_front() }
        }
    }

    fn get_glow(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32, face: i32) -> i32 {
        if self.lit && self.get_texture_at(level, x, y, z, face) == self.icon_front() {
            self.props.light_emission
        } else {
            0
        }
    }

    fn get_item_glow(&self, _face: i32, _data: i32) -> i32 {
        0
    }

    fn get_texture(&self, face: i32) -> Icon {
        if face == 1 || face == 0 {
            TOP
        } else if face == 3 {
            FRONT_OFF
        } else {
            SIDE
        }
    }
}
