//! `world.level.tile.LeverTile`: the lever, on a wall (data & 7 = 1-4) or the floor. Switching is WP05's.

use super::{Block, BlockProps, shape};
use crate::level::LevelSource;
use crate::material;
use pc_core::Aabb;

pub struct LeverBlock {
    props: BlockProps,
}

impl LeverBlock {
    pub fn new(id: i32) -> Self {
        LeverBlock { props: BlockProps::new(id, &material::DECORATION, false) }
    }
}

impl Block for LeverBlock {
    block_props!();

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
        12
    }

    fn get_shape(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Aabb {
        let dir = level.get_data(x, y, z) & 7;
        let mut r = 0.1875f32;
        if dir == 1 {
            shape(0.0, 0.2, 0.5 - r, r * 2.0, 0.8, 0.5 + r)
        } else if dir == 2 {
            shape(1.0 - r * 2.0, 0.2, 0.5 - r, 1.0, 0.8, 0.5 + r)
        } else if dir == 3 {
            shape(0.5 - r, 0.2, 0.0, 0.5 + r, 0.8, r * 2.0)
        } else if dir == 4 {
            shape(0.5 - r, 0.2, 1.0 - r * 2.0, 0.5 + r, 0.8, 1.0)
        } else {
            r = 0.25;
            shape(0.5 - r, 0.0, 0.5 - r, 0.5 + r, 0.6, 0.5 + r)
        }
    }

    fn is_signal_source(&self) -> bool {
        true
    }
}
