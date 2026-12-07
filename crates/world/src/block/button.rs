//! `world.level.tile.ButtonTile`: the stone button, on a wall (data & 7 = 1-4), pressed while data bit 8 is set.
//! Pressing is WP05's.
//!
//! Java left the shape alone for other data, so such a button kept whatever shape the last button had; here it has
//! its constructor's shape, the full cube.

use super::{Block, BlockProps, shape};
use crate::level::LevelSource;
use crate::material;
use pc_core::Aabb;

pub struct ButtonBlock {
    props: BlockProps,
}

impl ButtonBlock {
    pub fn new(id: i32) -> Self {
        ButtonBlock { props: BlockProps::new(id, &material::DECORATION, false).set_ticking(true) }
    }
}

impl Block for ButtonBlock {
    block_props!();

    fn get_aabb(&self, _level: &dyn LevelSource, _x: i32, _y: i32, _z: i32) -> Option<Aabb> {
        None
    }

    fn get_tick_delay(&self) -> i32 {
        20
    }

    fn is_solid_render(&self) -> bool {
        false
    }

    fn is_cube_shaped(&self) -> bool {
        false
    }

    fn get_shape(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Aabb {
        let data = level.get_data(x, y, z);
        let dir = data & 7;
        let pressed = (data & 8) > 0;
        let y0 = 0.375f32;
        let y1 = 0.625f32;
        let r = 0.1875f32;
        let d = if pressed { 0.0625f32 } else { 0.125f32 };
        match dir {
            1 => shape(0.0, y0, 0.5 - r, d, y1, 0.5 + r),
            2 => shape(1.0 - d, y0, 0.5 - r, 1.0, y1, 0.5 + r),
            3 => shape(0.5 - r, y0, 0.0, 0.5 + r, y1, d),
            4 => shape(0.5 - r, y0, 1.0 - d, 0.5 + r, y1, 1.0),
            _ => self.props.shape,
        }
    }

    fn is_signal_source(&self) -> bool {
        true
    }

    fn get_default_shape(&self) -> Aabb {
        let x = 0.1875f32;
        let y = 0.125f32;
        let z = 0.125f32;
        shape(0.5 - x, 0.5 - y, 0.5 - z, 0.5 + x, 0.5 + y, 0.5 + z)
    }
}
