//! `world.level.tile.ReedTile`: sugar cane. Growth and survival are WP05's.

use super::{Block, BlockProps};
use crate::level::LevelSource;
use crate::material;
use pc_core::Aabb;

pub struct ReedBlock {
    props: BlockProps,
}

impl ReedBlock {
    pub fn new(id: i32) -> Self {
        let ss = 0.375f32;
        ReedBlock {
            props: BlockProps::new(id, &material::PLANT, false)
                .set_shape(0.5 - ss, 0.0, 0.5 - ss, 0.5 + ss, 1.0, 0.5 + ss)
                .set_ticking(true),
        }
    }
}

impl Block for ReedBlock {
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
        1
    }
}
