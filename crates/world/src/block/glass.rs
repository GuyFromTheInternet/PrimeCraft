//! `world.level.tile.GlassTile`: glass.

use super::half_transparent::{half_transparent_props, half_transparent_should_render_face};
use super::{Block, BlockProps};
use crate::level::LevelSource;
use crate::material::Material;
use pc_core::Aabb;
use pc_core::JavaRandom;

pub struct GlassBlock {
    props: BlockProps,
    allow_same: bool,
}

impl GlassBlock {
    pub fn new(id: i32, material: &'static Material, allow_same: bool) -> Self {
        GlassBlock { props: half_transparent_props(id, material), allow_same }
    }
}

impl Block for GlassBlock {
    block_props!();

    fn get_resource_count(&self, _random: &mut JavaRandom) -> i32 {
        0
    }

    fn is_solid_render(&self) -> bool {
        false
    }

    fn should_render_face(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32, face: i32, shape: &Aabb) -> bool {
        half_transparent_should_render_face(self, self.allow_same, level, x, y, z, face, shape)
    }

    fn get_render_layer(&self) -> i32 {
        0
    }
}
