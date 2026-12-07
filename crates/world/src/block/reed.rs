//! `world.level.tile.ReedTile`: sugar cane, which grows up to three high on grass or dirt beside water.

use super::{Block, BlockProps};
use crate::level::LevelSource;
use crate::material;
use pc_core::Aabb;
use crate::ids::{block as tile, item};
use crate::level::Level;
use pc_core::JavaRandom;

pub struct ReedBlock {
    props: BlockProps,
}

impl ReedBlock {
    pub fn new(id: i32) -> Self {
        let ss = 0.375f32;
        ReedBlock {
            props: BlockProps::new(id, &material::PLANT, false)
                .set_shape(0.5 - ss, 0.0, 0.5 - ss, 0.5 + ss, 1.0, 0.5 + ss)
                .set_ticking(true),
        }
    }
}

impl Block for ReedBlock {
    block_props!();

    /// With room above and fewer than three canes in the stack, the age counts up, and at 15 a new cane grows on top.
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

    /// On another cane, or on grass or dirt with water beside the block below. It may replace anything.
    fn may_place(&self, level: &Level, x: i32, y: i32, z: i32) -> bool {
        let below = level.get_tile(x, y - 1, z);
        if below == self.props.id {
            true
        } else if below != tile::GRASS && below != tile::DIRT {
            false
        } else {
            *level.get_material(x - 1, y - 1, z) == material::WATER
                || *level.get_material(x + 1, y - 1, z) == material::WATER
                || *level.get_material(x, y - 1, z - 1) == material::WATER
                || *level.get_material(x, y - 1, z + 1) == material::WATER
        }
    }

    /// `checkAlive`.
    fn neighbor_changed(&self, level: &mut Level, x: i32, y: i32, z: i32, _type: i32) {
        if !self.can_survive(level, x, y, z) {
            let data = level.get_data(x, y, z);
            self.spawn_resources(level, x, y, z, data);
            level.set_tile(x, y, z, 0);
        }
    }

    fn can_survive(&self, level: &Level, x: i32, y: i32, z: i32) -> bool {
        self.may_place(level, x, y, z)
    }

    fn get_resource(&self, _data: i32, _random: &mut JavaRandom) -> i32 {
        item::REEDS
    }

    fn get_aabb(&self, _level: &dyn LevelSource, _x: i32, _y: i32, _z: i32) -> Option<Aabb> {
        None
    }

    fn is_solid_render(&self) -> bool {
        false
    }

    fn is_cube_shaped(&self) -> bool {
        false
    }

    fn get_render_shape(&self) -> i32 {
        1
    }
}
