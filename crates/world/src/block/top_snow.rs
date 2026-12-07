//! `world.level.tile.TopSnowTile`: the snow layer, as high as its data says.

use super::{Block, BlockProps, shape, tile_should_render_face};
use crate::level::LevelSource;
use crate::material;
use pc_core::Aabb;

pub struct TopSnowBlock {
    props: BlockProps,
}

impl TopSnowBlock {
    pub fn new(id: i32) -> Self {
        TopSnowBlock {
            props: BlockProps::new(id, &material::TOP_SNOW, false)
                .set_shape(0.0, 0.0, 0.0, 1.0, 0.125, 1.0)
                .set_ticking(true),
        }
    }
}

impl Block for TopSnowBlock {
    block_props!();

    /// Only layers of 3 and up stop entities, and then half a block high. Java read the x and z extent from the shape
    /// fields; the snow's shape is always a full square, so they are 0 and 1.
    fn get_aabb(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Option<Aabb> {
        let height = level.get_data(x, y, z) & 7;
        let s = self.get_shape(level, x, y, z);
        if height >= 3 {
            Some(Aabb::new(
                x as f64 + s.x0,
                y as f64 + s.y0,
                z as f64 + s.z0,
                x as f64 + s.x1,
                (y as f32 + 0.5f32) as f64,
                z as f64 + s.z1,
            ))
        } else {
            None
        }
    }

    fn is_solid_render(&self) -> bool {
        false
    }

    fn is_cube_shaped(&self) -> bool {
        false
    }

    fn get_shape(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Aabb {
        let height = level.get_data(x, y, z) & 7;
        let y1 = (2 * (1 + height)) as f32 / 16.0f32;
        shape(0.0, 0.0, 0.0, 1.0, y1, 1.0)
    }

    fn should_render_face(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32, face: i32, shape: &Aabb) -> bool {
        if face == 1 { true } else { tile_should_render_face(self, level, x, y, z, face, shape) }
    }
}
