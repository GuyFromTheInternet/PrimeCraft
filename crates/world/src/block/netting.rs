//! `world.level.tile.NettingTile` (PrimeCraft): a see-through net, green or blue (data 1), that entities pass through.

use super::{Block, BlockProps, Icon, tile_should_render_face};
use crate::level::LevelSource;
use crate::material;
use pc_core::Aabb;

pub struct NettingBlock {
    props: BlockProps,
}

impl NettingBlock {
    pub fn new(id: i32) -> Self {
        NettingBlock { props: BlockProps::new(id, &material::DECORATION, false) }
    }
}

impl Block for NettingBlock {
    block_props!();

    fn get_texture_data(&self, _face: i32, data: i32) -> Icon {
        if (data & 1) == 1 { Icon::new("netting_blue") } else { self.props.icon() }
    }

    fn is_solid_render(&self) -> bool {
        false
    }

    fn is_cube_shaped(&self) -> bool {
        false
    }

    fn get_render_layer(&self) -> i32 {
        1
    }

    fn should_render_face(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32, face: i32, shape: &Aabb) -> bool {
        if level.get_tile(x, y, z) == self.props.id {
            false
        } else {
            tile_should_render_face(self, level, x, y, z, face, shape)
        }
    }

    fn get_aabb(&self, _level: &dyn LevelSource, _x: i32, _y: i32, _z: i32) -> Option<Aabb> {
        None
    }
}
