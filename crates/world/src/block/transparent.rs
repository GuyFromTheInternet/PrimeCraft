//! `world.level.tile.TransparentTile`: a see-through block that may hide the faces between two of its kind
//! (`allowSame` false). Leaves are the one subclass.

use super::{Block, BlockProps, tile_should_render_face};
use crate::level::LevelSource;
use crate::material::Material;
use pc_core::Aabb;

pub struct TransparentBlock {
    props: BlockProps,
    allow_same: bool,
}

impl TransparentBlock {
    pub fn new(id: i32, material: &'static Material, allow_same: bool) -> Self {
        TransparentBlock { props: BlockProps::new(id, material, false), allow_same }
    }
}

/// `TransparentTile.shouldRenderFace`.
pub fn transparent_should_render_face<B: Block + ?Sized>(
    b: &B,
    allow_same: bool,
    level: &dyn LevelSource,
    x: i32,
    y: i32,
    z: i32,
    face: i32,
    shape: &Aabb,
) -> bool {
    let id = level.get_tile(x, y, z);
    if !allow_same && id == b.props().id { false } else { tile_should_render_face(b, level, x, y, z, face, shape) }
}

impl Block for TransparentBlock {
    block_props!();

    fn is_solid_render(&self) -> bool {
        false
    }

    fn should_render_face(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32, face: i32, shape: &Aabb) -> bool {
        transparent_should_render_face(self, self.allow_same, level, x, y, z, face, shape)
    }
}
