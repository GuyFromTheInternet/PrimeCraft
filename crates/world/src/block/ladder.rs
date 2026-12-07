//! `world.level.tile.LadderTile`: the ladder, on the wall its data (2-5) names. Climbing is the mob's
//! ([`crate::entity::Mob::on_ladder`]).
//!
//! Java set the ladder's shape inside `getAABB` and `getTileAABB` and left it alone for other data, so a ladder with
//! data outside 2-5 got whatever shape the last ladder had. Here such a ladder has its constructor's shape, the full
//! cube.

use super::{Block, BlockProps, shape};
use crate::level::LevelSource;
use crate::material;
use pc_core::Aabb;

pub struct LadderBlock {
    props: BlockProps,
}

impl LadderBlock {
    pub fn new(id: i32) -> Self {
        LadderBlock { props: BlockProps::new(id, &material::DECORATION, false) }
    }
}

impl Block for LadderBlock {
    block_props!();

    fn get_shape(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Aabb {
        let dir = level.get_data(x, y, z);
        let r = 0.125f32;
        match dir {
            2 => shape(0.0, 0.0, 1.0 - r, 1.0, 1.0, 1.0),
            3 => shape(0.0, 0.0, 0.0, 1.0, 1.0, r),
            4 => shape(1.0 - r, 0.0, 0.0, 1.0, 1.0, 1.0),
            5 => shape(0.0, 0.0, 0.0, r, 1.0, 1.0),
            _ => self.props.shape,
        }
    }

    fn is_solid_render(&self) -> bool {
        false
    }

    fn is_cube_shaped(&self) -> bool {
        false
    }

    fn get_render_shape(&self) -> i32 {
        8
    }
}
