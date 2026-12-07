//! `world.level.tile.Bush`: small plants (flowers, and the base of saplings, tall grass, dead bushes, mushrooms and
//! crops). Its survival rules (`mayPlace`, `canSurvive`, `checkAlive`) are WP05's.

use super::{Block, BlockProps};
use crate::level::LevelSource;
use crate::material;
use pc_core::Aabb;

pub struct BushBlock {
    props: BlockProps,
}

impl BushBlock {
    pub fn new(id: i32) -> Self {
        BushBlock { props: bush_props(id) }
    }
}

/// The `Bush` constructor: a plant, ticking, 0.4 wide and 0.6 high.
pub fn bush_props(id: i32) -> BlockProps {
    let ss = 0.2f32;
    BlockProps::new(id, &material::PLANT, false).set_ticking(true).set_shape(
        0.5 - ss,
        0.0,
        0.5 - ss,
        0.5 + ss,
        ss * 3.0,
        0.5 + ss,
    )
}

/// The render shape of `Bush`: crossed squares.
pub const BUSH_RENDER_SHAPE: i32 = 1;

impl Block for BushBlock {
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
        BUSH_RENDER_SHAPE
    }
}

/// Implements `Bush`'s overrides of the shape methods in a subclass: no collision box, not solid, not a cube.
macro_rules! bush_shape_methods {
    () => {
        fn get_aabb(
            &self,
            _level: &dyn $crate::level::LevelSource,
            _x: i32,
            _y: i32,
            _z: i32,
        ) -> Option<pc_core::Aabb> {
            None
        }

        fn is_solid_render(&self) -> bool {
            false
        }

        fn is_cube_shaped(&self) -> bool {
            false
        }
    };
}
pub(crate) use bush_shape_methods;
