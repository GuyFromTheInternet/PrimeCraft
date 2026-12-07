//! `world.level.tile.PistonBaseTile`: the piston and the sticky piston, facing data & 7, extended while data bit 8 is
//! set. Pushing is WP05's; `moving` lives in the level's [`crate::level::BlockRuntime`].
//!
//! Java chose the front texture by reading the shape fields too: the plain face only while the shape was the full
//! cube. The renderer sets the shape for the place before drawing, and that shape is the full cube exactly when the
//! arm is in, so here the front shows the plain face when the arm is in and the inner face when it is out.

use super::{Block, BlockProps, FULL_CUBE, Icon, at, shape, sound_type};
use crate::level::LevelSource;
use crate::material;
use pc_core::Aabb;
use pc_core::direction::OPPOSITE_FACING;

pub struct PistonBaseBlock {
    props: BlockProps,
    sticky: bool,
}

impl PistonBaseBlock {
    pub fn new(id: i32, sticky: bool) -> Self {
        PistonBaseBlock {
            props: BlockProps::new(id, &material::PISTON, false)
                .set_sound_type(&sound_type::STONE)
                .set_destroy_time(0.5),
            sticky,
        }
    }

    pub fn is_sticky(&self) -> bool {
        self.sticky
    }

    fn top(&self) -> Icon {
        if self.sticky { Icon::new("piston_top_sticky") } else { Icon::new("piston_top_normal") }
    }

    pub fn get_facing_from_data(data: i32) -> i32 {
        data & 7
    }

    pub fn is_arm_out(data: i32) -> bool {
        (data & 8) != 0
    }
}

impl Block for PistonBaseBlock {
    block_props!();

    /// `this.icon`: the top, plain or sticky.
    fn get_texture(&self, _face: i32) -> Icon {
        self.top()
    }

    fn get_texture_data(&self, face: i32, data: i32) -> Icon {
        let facing = Self::get_facing_from_data(data);
        let top = self.top();
        if facing > 5 {
            top
        } else if face == facing {
            if !Self::is_arm_out(data) { top } else { Icon::new("piston_inner") }
        } else if face == OPPOSITE_FACING[facing as usize] {
            Icon::new("piston_bottom")
        } else {
            Icon::new("piston_side")
        }
    }

    fn get_render_shape(&self) -> i32 {
        16
    }

    fn is_solid_render(&self) -> bool {
        false
    }

    /// Shortened by a quarter on the facing side while the arm is out.
    fn get_shape(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Aabb {
        let data = level.get_data(x, y, z);
        if Self::is_arm_out(data) {
            match Self::get_facing_from_data(data) {
                0 => shape(0.0, 0.25, 0.0, 1.0, 1.0, 1.0),
                1 => shape(0.0, 0.0, 0.0, 1.0, 0.75, 1.0),
                2 => shape(0.0, 0.0, 0.25, 1.0, 1.0, 1.0),
                3 => shape(0.0, 0.0, 0.0, 1.0, 1.0, 0.75),
                4 => shape(0.25, 0.0, 0.0, 1.0, 1.0, 1.0),
                5 => shape(0.0, 0.0, 0.0, 0.75, 1.0, 1.0),
                _ => self.props.shape,
            }
        } else {
            FULL_CUBE
        }
    }

    fn get_default_shape(&self) -> Aabb {
        FULL_CUBE
    }

    /// Entities collide with the whole block, arm out or not.
    fn add_aabbs(&self, _level: &dyn LevelSource, x: i32, y: i32, z: i32, bb: &Aabb, boxes: &mut Vec<Aabb>) {
        let aabb = at(FULL_CUBE, x, y, z);
        if bb.intersects(&aabb) {
            boxes.push(aabb);
        }
    }

    fn is_cube_shaped(&self) -> bool {
        false
    }
}
