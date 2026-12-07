//! `world.level.tile.TrapDoorTile`: the trapdoor, a slab on the floor when shut and against a wall when open.

use super::{Block, BlockProps, shape, tile_clip};
use crate::level::LevelSource;
use crate::material::Material;
use pc_core::{Aabb, HitResult, Vec3};

pub struct TrapDoorBlock {
    props: BlockProps,
}

impl TrapDoorBlock {
    pub fn new(id: i32, material: &'static Material) -> Self {
        let r = 0.5f32;
        let h = 1.0f32;
        TrapDoorBlock {
            props: BlockProps::new(id, material, false).set_shape(0.5 - r, 0.0, 0.5 - r, 0.5 + r, h, 0.5 + r),
        }
    }

    /// `setShape(int data)`, returned.
    pub fn shape_for(data: i32) -> Aabb {
        let r = 0.1875f32;
        let mut s = shape(0.0, 0.0, 0.0, 1.0, r, 1.0);
        if Self::is_open(data) {
            if (data & 3) == 0 {
                s = shape(0.0, 0.0, 1.0 - r, 1.0, 1.0, 1.0);
            }
            if (data & 3) == 1 {
                s = shape(0.0, 0.0, 0.0, 1.0, 1.0, r);
            }
            if (data & 3) == 2 {
                s = shape(1.0 - r, 0.0, 0.0, 1.0, 1.0, 1.0);
            }
            if (data & 3) == 3 {
                s = shape(0.0, 0.0, 0.0, r, 1.0, 1.0);
            }
        }
        s
    }

    pub fn is_open(data: i32) -> bool {
        (data & 4) != 0
    }
}

impl Block for TrapDoorBlock {
    block_props!();

    fn is_solid_render(&self) -> bool {
        false
    }

    fn is_cube_shaped(&self) -> bool {
        false
    }

    fn get_render_shape(&self) -> i32 {
        0
    }

    fn get_shape(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Aabb {
        Self::shape_for(level.get_data(x, y, z))
    }

    fn get_default_shape(&self) -> Aabb {
        let r = 0.1875f32;
        shape(0.0, 0.5 - r / 2.0, 0.0, 1.0, 0.5 + r / 2.0, 1.0)
    }

    fn clip(&self, level: &dyn LevelSource, xt: i32, yt: i32, zt: i32, a: Vec3, b: Vec3) -> Option<HitResult> {
        tile_clip(self.get_shape(level, xt, yt, zt), xt, yt, zt, a, b)
    }
}
