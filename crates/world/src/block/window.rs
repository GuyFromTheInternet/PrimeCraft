//! `world.level.tile.WindowTile` (PrimeCraft): the PVC window, see-through glass drawn in the translucent layer.

use super::half_transparent::{half_transparent_props, half_transparent_should_render_face};
use super::{Block, BlockProps};
use crate::level::LevelSource;
use crate::material;
use pc_core::Aabb;
use pc_core::JavaRandom;

pub struct WindowBlock {
    props: BlockProps,
}

impl WindowBlock {
    pub fn new(id: i32) -> Self {
        WindowBlock { props: half_transparent_props(id, &material::GLASS) }
    }
}

impl Block for WindowBlock {
    block_props!();

    fn get_resource_count(&self, _random: &mut JavaRandom) -> i32 {
        0
    }

    fn is_solid_render(&self) -> bool {
        false
    }

    fn should_render_face(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32, face: i32, shape: &Aabb) -> bool {
        half_transparent_should_render_face(self, false, level, x, y, z, face, shape)
    }

    fn get_render_layer(&self) -> i32 {
        1
    }
}
