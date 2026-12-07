//! `world.level.tile.PortalTile`: the Nether portal, a thin pane along whichever axis its neighbours run.

use super::half_transparent::half_transparent_props;
use super::{Block, BlockProps, shape};
use crate::level::LevelSource;
use crate::material;
use pc_core::Aabb;

pub struct PortalBlock {
    props: BlockProps,
}

impl PortalBlock {
    pub fn new(id: i32) -> Self {
        PortalBlock { props: half_transparent_props(id, &material::PORTAL) }
    }
}

impl Block for PortalBlock {
    block_props!();

    fn get_aabb(&self, _level: &dyn LevelSource, _x: i32, _y: i32, _z: i32) -> Option<Aabb> {
        None
    }

    fn get_shape(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Aabb {
        let id = self.props.id;
        if level.get_tile(x - 1, y, z) != id && level.get_tile(x + 1, y, z) != id {
            let xr = 0.125f32;
            let zr = 0.5f32;
            shape(0.5 - xr, 0.0, 0.5 - zr, 0.5 + xr, 1.0, 0.5 + zr)
        } else {
            let xr = 0.5f32;
            let zr = 0.125f32;
            shape(0.5 - xr, 0.0, 0.5 - zr, 0.5 + xr, 1.0, 0.5 + zr)
        }
    }

    fn is_solid_render(&self) -> bool {
        false
    }

    fn is_cube_shaped(&self) -> bool {
        false
    }

    fn should_render_face(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32, face: i32, _shape: &Aabb) -> bool {
        let id = self.props.id;
        if level.get_tile(x, y, z) == id {
            return false;
        }
        let w = level.get_tile(x - 1, y, z) == id && level.get_tile(x - 2, y, z) != id;
        let e = level.get_tile(x + 1, y, z) == id && level.get_tile(x + 2, y, z) != id;
        let n = level.get_tile(x, y, z - 1) == id && level.get_tile(x, y, z - 2) != id;
        let s = level.get_tile(x, y, z + 1) == id && level.get_tile(x, y, z + 2) != id;
        let we = w || e;
        let ns = n || s;
        (we && (face == 4 || face == 5)) || (ns && (face == 2 || face == 3))
    }

    fn get_render_layer(&self) -> i32 {
        1
    }
}
