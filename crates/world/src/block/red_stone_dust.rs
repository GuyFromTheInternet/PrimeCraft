//! `world.level.tile.RedStoneDustTile`: redstone wire. The power network is WP05's; `shouldSignal` and `toUpdate`
//! live in the level's [`crate::level::BlockRuntime`].

use super::{Block, BlockProps, Icon};
use crate::level::LevelSource;
use crate::material;
use pc_core::Aabb;

pub struct RedStoneDustBlock {
    props: BlockProps,
}

impl RedStoneDustBlock {
    pub fn new(id: i32) -> Self {
        RedStoneDustBlock {
            props: BlockProps::new(id, &material::DECORATION, false).set_shape(0.0, 0.0, 0.0, 1.0, 0.0625, 1.0),
        }
    }

    /// `iconLine`: the straight wire.
    pub fn icon_line(&self) -> Icon {
        Icon::new("redstone_dust_line")
    }

    /// `iconCrossOverlay`.
    pub fn icon_cross_overlay(&self) -> Icon {
        Icon::new("redstone_dust_cross_overlay")
    }

    /// `iconLineOverlay`.
    pub fn icon_line_overlay(&self) -> Icon {
        Icon::new("redstone_dust_line_overlay")
    }
}

impl Block for RedStoneDustBlock {
    block_props!();

    fn get_texture(&self, _face: i32) -> Icon {
        Icon::new("redstone_dust_cross")
    }

    fn get_texture_data(&self, _face: i32, _data: i32) -> Icon {
        Icon::new("redstone_dust_cross")
    }

    fn get_aabb(&self, _level: &dyn LevelSource, _x: i32, _y: i32, _z: i32) -> Option<Aabb> {
        None
    }

    fn is_solid_render(&self) -> bool {
        false
    }

    fn is_cube_shaped(&self) -> bool {
        false
    }

    fn get_render_shape(&self) -> i32 {
        5
    }

    fn get_color_at(&self, _level: &dyn LevelSource, _x: i32, _y: i32, _z: i32) -> i32 {
        8388608
    }

    /// Java returned the field `shouldSignal`, which is `false` only inside the wire's own power update, where
    /// nothing asks this. So it is `true`.
    fn is_signal_source(&self) -> bool {
        true
    }
}

/// `RedStoneDustTile.shouldConnectTo`: whether wire at a neighbour of (x, y, z) reaches toward it: other wire, any
/// signal source, and a repeater facing along `direction` (-1 for none).
pub fn should_connect_to(level: &dyn LevelSource, x: i32, y: i32, z: i32, direction: i32) -> bool {
    let tile = level.get_tile(x, y, z);
    if tile == crate::ids::block::RED_STONE_DUST {
        return true;
    }
    if tile == 0 {
        return false;
    }
    if super::blocks().get(tile).is_some_and(|b| b.is_signal_source()) {
        return true;
    }
    if tile != crate::ids::block::DIODE_OFF && tile != crate::ids::block::DIODE_ON {
        return false;
    }
    let data = level.get_data(x, y, z);
    direction == pc_core::direction::DIRECTION_OPPOSITE[(data & 3) as usize]
}
