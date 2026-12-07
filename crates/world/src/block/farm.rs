//! `world.level.tile.FarmTile`: farmland, a sixteenth low, dry or wet (data above 0). Drying and trampling are WP05's.

use super::{Block, BlockProps, Icon, blocks};
use crate::level::LevelSource;
use crate::material;
use pc_core::Aabb;

pub struct FarmBlock {
    props: BlockProps,
}

impl FarmBlock {
    pub fn new(id: i32) -> Self {
        FarmBlock {
            props: BlockProps::new(id, &material::DIRT, false)
                .set_ticking(true)
                .set_shape(0.0, 0.0, 0.0, 1.0, 0.9375, 1.0)
                .set_light_block(255),
        }
    }
}

impl Block for FarmBlock {
    block_props!();

    /// Entities stand on a full block, though it is drawn lower.
    fn get_aabb(&self, _level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Option<Aabb> {
        Some(Aabb::new(x as f64, y as f64, z as f64, (x + 1) as f64, (y + 1) as f64, (z + 1) as f64))
    }

    fn is_solid_render(&self) -> bool {
        false
    }

    fn is_cube_shaped(&self) -> bool {
        false
    }

    fn get_texture(&self, _face: i32) -> Icon {
        Icon::new("farmland_dry")
    }

    fn get_texture_data(&self, face: i32, data: i32) -> Icon {
        if face == 1 && data > 0 {
            Icon::new("farmland_wet")
        } else if face == 1 {
            Icon::new("farmland_dry")
        } else {
            blocks().block(crate::ids::block::DIRT).get_texture(face)
        }
    }
}
