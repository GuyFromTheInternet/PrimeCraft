//! `world.level.tile.FenceTile`: the fence, one and a half blocks high to entities.

use super::tile_may_place;
use super::{Block, BlockProps};
use crate::level::Level;
use crate::level::LevelSource;
use crate::material;
use pc_core::Aabb;

pub struct FenceBlock {
    props: BlockProps,
}

impl FenceBlock {
    pub fn new(id: i32) -> Self {
        FenceBlock { props: BlockProps::new(id, &material::WOOD, false) }
    }
}

impl Block for FenceBlock {
    block_props!();

    /// On another fence, or on a solid block where the place is free.
    fn may_place(&self, level: &Level, x: i32, y: i32, z: i32) -> bool {
        if level.get_tile(x, y - 1, z) == self.props.id {
            true
        } else if !level.get_material(x, y - 1, z).is_solid() {
            false
        } else {
            tile_may_place(level, x, y, z)
        }
    }

    /// `y + 1.5F` is float arithmetic in Java.
    fn get_aabb(&self, _level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Option<Aabb> {
        Some(Aabb::new(x as f64, y as f64, z as f64, (x + 1) as f64, (y as f32 + 1.5f32) as f64, (z + 1) as f64))
    }

    fn is_solid_render(&self) -> bool {
        false
    }

    fn is_cube_shaped(&self) -> bool {
        false
    }

    fn get_render_shape(&self) -> i32 {
        11
    }
}
