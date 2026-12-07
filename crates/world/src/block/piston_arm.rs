//! `world.level.tile.PistonArmTile`: the piston's extended arm, facing data & 7, sticky while data bit 8 is set.
//!
//! Java's `headIcon` was the renderer's: it set it while drawing a moving piston head. The renderer (WP14) passes
//! that texture itself. `getAABB` was not overridden, so it read the shape fields, which `addAABBs` leaves as the
//! full cube: here it is the full cube.

use super::{Block, BlockProps, FULL_CUBE, Icon, at, blocks, shape, sound_type};
use crate::ids::block as tile;
use crate::level::{Level, LevelSource};
use crate::material;
use pc_core::direction::{OPPOSITE_FACING, STEP_X, STEP_Y, STEP_Z};
use pc_core::{Aabb, JavaRandom};

pub struct PistonArmBlock {
    props: BlockProps,
}

impl PistonArmBlock {
    pub fn new(id: i32) -> Self {
        PistonArmBlock {
            props: BlockProps::new(id, &material::PISTON, false)
                .set_sound_type(&sound_type::STONE)
                .set_destroy_time(0.5),
        }
    }

    /// `getSideIcon`.
    pub fn get_side_icon(&self) -> Icon {
        Icon::new("piston_side")
    }

    /// The plate and the rod `addAABBs` adds, by facing.
    pub fn parts(facing: i32) -> Option<[Aabb; 2]> {
        Some(match facing {
            0 => [shape(0.0, 0.0, 0.0, 1.0, 0.25, 1.0), shape(0.375, 0.25, 0.375, 0.625, 1.0, 0.625)],
            1 => [shape(0.0, 0.75, 0.0, 1.0, 1.0, 1.0), shape(0.375, 0.0, 0.375, 0.625, 0.75, 0.625)],
            2 => [shape(0.0, 0.0, 0.0, 1.0, 1.0, 0.25), shape(0.25, 0.375, 0.25, 0.75, 0.625, 1.0)],
            3 => [shape(0.0, 0.0, 0.75, 1.0, 1.0, 1.0), shape(0.25, 0.375, 0.0, 0.75, 0.625, 0.75)],
            4 => [shape(0.0, 0.0, 0.0, 0.25, 1.0, 1.0), shape(0.375, 0.25, 0.25, 0.625, 0.75, 1.0)],
            5 => [shape(0.75, 0.0, 0.0, 1.0, 1.0, 1.0), shape(0.0, 0.375, 0.25, 0.75, 0.625, 0.75)],
            _ => return None,
        })
    }
}

impl Block for PistonArmBlock {
    block_props!();

    /// Breaking the arm breaks the extended piston behind it, which drops itself. Facings 6 and 7 threw in Java; here
    /// they do nothing.
    fn on_remove(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        let data = level.get_data(x, y, z);
        let Some(&facing) = OPPOSITE_FACING.get((data & 7) as usize) else { return };
        let f = facing as usize;
        let (x, y, z) = (x + STEP_X[f], y + STEP_Y[f], z + STEP_Z[f]);
        let old = level.get_tile(x, y, z);
        if old == tile::PISTON_BASE || old == tile::PISTON_STICKY_BASE {
            let data = level.get_data(x, y, z);
            if (data & 8) != 0 {
                blocks().block(old).spawn_resources(level, x, y, z, data);
                level.set_tile(x, y, z, 0);
            }
        }
    }

    fn may_place(&self, _level: &Level, _x: i32, _y: i32, _z: i32) -> bool {
        false
    }

    fn may_place_on_face(&self, _level: &Level, _x: i32, _y: i32, _z: i32, _face: i32) -> bool {
        false
    }

    fn get_resource_count(&self, _random: &mut JavaRandom) -> i32 {
        0
    }

    /// Without a piston behind it the arm goes; with one, the piston hears the change. Facings 6 and 7 threw in Java;
    /// here they look at the arm's own place, so the arm goes.
    fn neighbor_changed(&self, level: &mut Level, x: i32, y: i32, z: i32, type_: i32) {
        let facing = (level.get_data(x, y, z) & 7) as usize;
        let (sx, sy, sz) = if facing < 6 { (STEP_X[facing], STEP_Y[facing], STEP_Z[facing]) } else { (0, 0, 0) };
        let t = level.get_tile(x - sx, y - sy, z - sz);
        if t != tile::PISTON_BASE && t != tile::PISTON_STICKY_BASE {
            level.set_tile(x, y, z, 0);
        } else {
            blocks().block(t).neighbor_changed(level, x - sx, y - sy, z - sz, type_);
        }
    }

    /// `this.icon`: the plain top.
    fn get_texture(&self, _face: i32) -> Icon {
        Icon::new("piston_top_normal")
    }

    /// Facings 6 and 7 threw in Java (`OPPOSITE_FACING[facing]` out of bounds); here they show the side.
    fn get_texture_data(&self, face: i32, data: i32) -> Icon {
        let facing = data & 7;
        if face == facing {
            if (data & 8) != 0 { Icon::new("piston_top_sticky") } else { Icon::new("piston_top_normal") }
        } else if (0..6).contains(&facing) && face == OPPOSITE_FACING[facing as usize] {
            Icon::new("piston_top_normal")
        } else {
            Icon::new("piston_side")
        }
    }

    fn get_render_shape(&self) -> i32 {
        17
    }

    fn is_solid_render(&self) -> bool {
        false
    }

    fn is_cube_shaped(&self) -> bool {
        false
    }

    fn add_aabbs(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32, bb: &Aabb, boxes: &mut Vec<Aabb>) {
        if let Some(parts) = Self::parts(level.get_data(x, y, z) & 7) {
            for part in parts {
                let aabb = at(part, x, y, z);
                if bb.intersects(&aabb) {
                    boxes.push(aabb);
                }
            }
        }
    }

    fn get_aabb(&self, _level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Option<Aabb> {
        Some(at(FULL_CUBE, x, y, z))
    }

    /// The plate at the facing end. Facings 6 and 7 leave the shape as it was: here the constructor's.
    fn get_shape(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Aabb {
        match level.get_data(x, y, z) & 7 {
            0 => shape(0.0, 0.0, 0.0, 1.0, 0.25, 1.0),
            1 => shape(0.0, 0.75, 0.0, 1.0, 1.0, 1.0),
            2 => shape(0.0, 0.0, 0.0, 1.0, 1.0, 0.25),
            3 => shape(0.0, 0.0, 0.75, 1.0, 1.0, 1.0),
            4 => shape(0.0, 0.0, 0.0, 0.25, 1.0, 1.0),
            5 => shape(0.75, 0.0, 0.0, 1.0, 1.0, 1.0),
            _ => self.props.shape,
        }
    }
}
