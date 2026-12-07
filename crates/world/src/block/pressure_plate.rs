//! `world.level.tile.PressurePlateTile`: the stone and wooden pressure plates. Sensing entities is WP05's.

use super::{Block, BlockProps, shape};
use crate::level::LevelSource;
use crate::material::Material;
use pc_core::Aabb;

/// `PressurePlateTile.Sensitivity`: what presses the plate.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Sensitivity {
    Everything,
    Mobs,
    Players,
}

pub struct PressurePlateBlock {
    props: BlockProps,
    sensitivity: Sensitivity,
}

impl PressurePlateBlock {
    pub fn new(id: i32, sensitivity: Sensitivity, material: &'static Material) -> Self {
        let o = 0.0625f32;
        PressurePlateBlock {
            props: BlockProps::new(id, material, false).set_ticking(true).set_shape(
                o,
                0.0,
                o,
                1.0 - o,
                0.03125,
                1.0 - o,
            ),
            sensitivity,
        }
    }

    pub fn sensitivity(&self) -> Sensitivity {
        self.sensitivity
    }
}

impl Block for PressurePlateBlock {
    block_props!();

    fn get_tick_delay(&self) -> i32 {
        20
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

    fn get_shape(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Aabb {
        let pressed = level.get_data(x, y, z) == 1;
        let o = 0.0625f32;
        if pressed { shape(o, 0.0, o, 1.0 - o, 0.03125, 1.0 - o) } else { shape(o, 0.0, o, 1.0 - o, 0.0625, 1.0 - o) }
    }

    fn is_signal_source(&self) -> bool {
        true
    }

    fn get_default_shape(&self) -> Aabb {
        let x = 0.5f32;
        let y = 0.125f32;
        let z = 0.5f32;
        shape(0.5 - x, 0.5 - y, 0.5 - z, 0.5 + x, 0.5 + y, 0.5 + z)
    }

    fn get_piston_reaction(&self) -> i32 {
        1
    }
}
