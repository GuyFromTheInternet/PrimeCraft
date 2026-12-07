//! `world.level.tile.CactusTile`: cactus, a sixteenth narrower than a block on each side.

use super::{Block, BlockProps, Icon};
use crate::level::LevelSource;
use crate::material;
use pc_core::Aabb;

pub struct CactusBlock {
    props: BlockProps,
}

impl CactusBlock {
    pub fn new(id: i32) -> Self {
        CactusBlock { props: BlockProps::new(id, &material::CACTUS, false).set_ticking(true) }
    }
}

impl Block for CactusBlock {
    block_props!();

    /// The collision box stops a sixteenth below the top, so entities on it touch its sides. Java adds the float
    /// inset to the int position in float arithmetic.
    fn get_aabb(&self, _level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Option<Aabb> {
        let r = 0.0625f32;
        Some(Aabb::new(
            (x as f32 + r) as f64,
            y as f64,
            (z as f32 + r) as f64,
            ((x + 1) as f32 - r) as f64,
            ((y + 1) as f32 - r) as f64,
            ((z + 1) as f32 - r) as f64,
        ))
    }

    fn get_tile_aabb(&self, _level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Aabb {
        let r = 0.0625f32;
        Aabb::new(
            (x as f32 + r) as f64,
            y as f64,
            (z as f32 + r) as f64,
            ((x + 1) as f32 - r) as f64,
            (y + 1) as f64,
            ((z + 1) as f32 - r) as f64,
        )
    }

    fn get_texture(&self, face: i32) -> Icon {
        if face == 1 {
            Icon::new("cactus_top")
        } else if face == 0 {
            Icon::new("cactus_bottom")
        } else {
            Icon::new("cactus_side")
        }
    }

    fn is_cube_shaped(&self) -> bool {
        false
    }

    fn is_solid_render(&self) -> bool {
        false
    }

    fn get_render_shape(&self) -> i32 {
        13
    }
}
