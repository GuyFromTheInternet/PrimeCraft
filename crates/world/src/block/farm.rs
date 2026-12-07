//! `world.level.tile.FarmTile`: farmland, a sixteenth low, dry or wet (data above 0). It dries out away from water,
//! turns back to dirt when trampled, covered or dry without crops.

use super::{Block, BlockProps, Icon, blocks};
use crate::entity::Entity;
use crate::ids::block as tile;
use crate::level::Level;
use crate::level::LevelSource;
use crate::material;
use pc_core::Aabb;
use pc_core::JavaRandom;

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

    /// `isUnderCrops`: wheat on it.
    fn is_under_crops(&self, level: &Level, x: i32, y: i32, z: i32) -> bool {
        let r = 0;
        for xx in x - r..=x + r {
            for zz in z - r..=z + r {
                if level.get_tile(xx, y + 1, zz) == tile::CROPS {
                    return true;
                }
            }
        }
        false
    }

    /// `isNearWater`: water within 4 blocks across, at its height or one up.
    fn is_near_water(&self, level: &Level, x: i32, y: i32, z: i32) -> bool {
        for xx in x - 4..=x + 4 {
            for yy in y..=y + 1 {
                for zz in z - 4..=z + 4 {
                    if *level.get_material(xx, yy, zz) == material::WATER {
                        return true;
                    }
                }
            }
        }
        false
    }
}

impl Block for FarmBlock {
    block_props!();

    /// One time in five: wet again near water or in rain; otherwise a step drier, and dirt once dry without crops.
    fn tick(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        if level.random.next_int_bounded(5) == 0 {
            if !self.is_near_water(level, x, y, z) && !level.is_raining_on(x, y + 1, z) {
                let moisture = level.get_data(x, y, z);
                if moisture > 0 {
                    level.set_data(x, y, z, moisture - 1);
                } else if !self.is_under_crops(level, x, y, z) {
                    level.set_tile(x, y, z, tile::DIRT);
                }
            } else {
                level.set_data(x, y, z, 7);
            }
        }
    }

    /// Trampled back to dirt one time in four, by any entity.
    fn step_on(&self, level: &mut Level, x: i32, y: i32, z: i32, _entity: &mut dyn Entity) {
        if level.random.next_int_bounded(4) == 0 {
            level.set_tile(x, y, z, tile::DIRT);
        }
    }

    /// Dirt again under anything solid.
    fn neighbor_changed(&self, level: &mut Level, x: i32, y: i32, z: i32, _type: i32) {
        if level.get_material(x, y + 1, z).is_solid() {
            level.set_tile(x, y, z, tile::DIRT);
        }
    }

    /// Dirt's drop.
    fn get_resource(&self, _data: i32, random: &mut JavaRandom) -> i32 {
        blocks().block(tile::DIRT).get_resource(0, random)
    }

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
