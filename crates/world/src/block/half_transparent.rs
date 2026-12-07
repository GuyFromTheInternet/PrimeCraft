//! `world.level.tile.HalfTransparentTile`: the base of glass, ice, the portal and PrimeCraft's window, which hide
//! the faces between two of their kind unless `allowSame`.

use super::{Block, BlockProps, tile_should_render_face};
use crate::level::LevelSource;
use crate::material::Material;
use pc_core::Aabb;

pub struct HalfTransparentBlock {
    props: BlockProps,
    allow_same: bool,
}

impl HalfTransparentBlock {
    pub fn new(id: i32, material: &'static Material, allow_same: bool) -> Self {
        HalfTransparentBlock { props: half_transparent_props(id, material), allow_same }
    }
}

/// The `HalfTransparentTile` constructor: `isSolidRender()` is `false` from the start.
pub fn half_transparent_props(id: i32, material: &'static Material) -> BlockProps {
    BlockProps::new(id, material, false)
}

/// `HalfTransparentTile.shouldRenderFace`.
pub fn half_transparent_should_render_face<B: Block + ?Sized>(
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

impl Block for HalfTransparentBlock {
    block_props!();

    fn is_solid_render(&self) -> bool {
        false
    }

    fn should_render_face(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32, face: i32, shape: &Aabb) -> bool {
        half_transparent_should_render_face(self, self.allow_same, level, x, y, z, face, shape)
    }
}
