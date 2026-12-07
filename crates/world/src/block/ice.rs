//! `world.level.tile.IceTile`: ice, slippery and translucent.

use super::half_transparent::{half_transparent_props, half_transparent_should_render_face};
use super::{Block, BlockProps};
use crate::level::LevelSource;
use crate::material;
use pc_core::Aabb;

pub struct IceBlock {
    props: BlockProps,
}

impl IceBlock {
    pub fn new(id: i32) -> Self {
        let mut props = half_transparent_props(id, &material::ICE).set_ticking(true);
        props.friction = 0.98;
        IceBlock { props }
    }
}

impl Block for IceBlock {
    block_props!();

    fn is_solid_render(&self) -> bool {
        false
    }

    fn get_render_layer(&self) -> i32 {
        1
    }

    /// b1.7.3 asks its parent about the opposite face (`1 - face`), which only matters for the shape test: the shape
    /// is the full cube, so the answer is the parent's.
    fn should_render_face(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32, face: i32, shape: &Aabb) -> bool {
        half_transparent_should_render_face(self, false, level, x, y, z, 1 - face, shape)
    }

    fn get_piston_reaction(&self) -> i32 {
        0
    }
}
