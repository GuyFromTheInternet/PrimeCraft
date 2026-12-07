//! `world.level.tile.CactusTile`: cactus, a sixteenth narrower than a block on each side, which grows up to three
//! high on sand, breaks when anything solid is beside it, and hurts what touches it.

use super::tile_may_place;
use super::{Block, BlockProps, Icon};
use crate::entity::{Entity, Source};
use crate::ids::block as tile;
use crate::level::Level;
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

    /// As sugar cane: the age counts up, and at 15 a new block grows on top of a stack under three.
    fn tick(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        if level.is_empty_tile(x, y + 1, z) {
            let mut height = 1;
            while level.get_tile(x, y - height, z) == self.props.id {
                height += 1;
            }
            if height < 3 {
                let age = level.get_data(x, y, z);
                if age == 15 {
                    level.set_tile(x, y + 1, z, self.props.id);
                    level.set_data(x, y, z, 0);
                } else {
                    level.set_data(x, y, z, age + 1);
                }
            }
        }
    }

    fn may_place(&self, level: &Level, x: i32, y: i32, z: i32) -> bool {
        tile_may_place(level, x, y, z) && self.can_survive(level, x, y, z)
    }

    fn neighbor_changed(&self, level: &mut Level, x: i32, y: i32, z: i32, _type: i32) {
        if !self.can_survive(level, x, y, z) {
            let data = level.get_data(x, y, z);
            self.spawn_resources(level, x, y, z, data);
            level.set_tile(x, y, z, 0);
        }
    }

    /// Nothing solid on its four sides, and cactus or sand below.
    fn can_survive(&self, level: &Level, x: i32, y: i32, z: i32) -> bool {
        if level.get_material(x - 1, y, z).is_solid()
            || level.get_material(x + 1, y, z).is_solid()
            || level.get_material(x, y, z - 1).is_solid()
            || level.get_material(x, y, z + 1).is_solid()
        {
            return false;
        }
        let below = level.get_tile(x, y - 1, z);
        below == tile::CACTUS || below == tile::SAND
    }

    fn entity_inside(&self, level: &mut Level, _x: i32, _y: i32, _z: i32, entity: &mut dyn Entity) {
        entity.hurt(level, Source::None, 1);
    }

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
