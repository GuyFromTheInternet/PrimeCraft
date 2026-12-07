//! `world.level.tile.WebTile`: cobweb, which slows what is in it (WP05).

use super::{Block, BlockProps};
use crate::level::LevelSource;
use crate::material;
use pc_core::Aabb;

pub struct WebBlock {
    props: BlockProps,
}

impl WebBlock {
    pub fn new(id: i32) -> Self {
        WebBlock { props: BlockProps::new(id, &material::WEB, false) }
    }
}

impl Block for WebBlock {
    block_props!();

    fn is_solid_render(&self) -> bool {
        false
    }

    fn get_aabb(&self, _level: &dyn LevelSource, _x: i32, _y: i32, _z: i32) -> Option<Aabb> {
        None
    }

    fn get_render_shape(&self) -> i32 {
        1
    }

    fn is_cube_shaped(&self) -> bool {
        false
    }
}
