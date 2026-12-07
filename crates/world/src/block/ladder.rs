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
use crate::level::Level;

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

    /// Beside any solid block.
    fn may_place(&self, level: &Level, x: i32, y: i32, z: i32) -> bool {
        level.is_solid_tile(x - 1, y, z)
            || level.is_solid_tile(x + 1, y, z)
            || level.is_solid_tile(x, y, z - 1)
            || level.is_solid_tile(x, y, z + 1)
    }

    /// Hangs on the face it was placed against, or failing that the first solid wall in the order south, north,
    /// east, west. The checks run on, so a later wall can win over an earlier one when the face names it.
    fn set_placed_on_face(&self, level: &mut Level, x: i32, y: i32, z: i32, face: i32) {
        let mut dir = level.get_data(x, y, z);
        if (dir == 0 || face == 2) && level.is_solid_tile(x, y, z + 1) {
            dir = 2;
        }
        if (dir == 0 || face == 3) && level.is_solid_tile(x, y, z - 1) {
            dir = 3;
        }
        if (dir == 0 || face == 4) && level.is_solid_tile(x + 1, y, z) {
            dir = 4;
        }
        if (dir == 0 || face == 5) && level.is_solid_tile(x - 1, y, z) {
            dir = 5;
        }
        level.set_data(x, y, z, dir);
    }

    /// Drops when its wall is gone.
    fn neighbor_changed(&self, level: &mut Level, x: i32, y: i32, z: i32, _type: i32) {
        let face = level.get_data(x, y, z);
        let ok = (face == 2 && level.is_solid_tile(x, y, z + 1))
            || (face == 3 && level.is_solid_tile(x, y, z - 1))
            || (face == 4 && level.is_solid_tile(x + 1, y, z))
            || (face == 5 && level.is_solid_tile(x - 1, y, z));
        if !ok {
            self.spawn_resources(level, x, y, z, face);
            level.set_tile(x, y, z, 0);
        }
    }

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
