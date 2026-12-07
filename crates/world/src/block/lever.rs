//! `world.level.tile.LeverTile`: the lever, on a wall (data & 7 = 1-4) or the floor (5 and 6, two ways round), on
//! while data bit 8 is set.

use super::{Block, BlockProps, shape};
use crate::level::LevelSource;
use crate::material;
use pc_core::Aabb;
use super::button::update_attached;
use crate::entity::Entity;
use crate::level::Level;

pub struct LeverBlock {
    props: BlockProps,
}

impl LeverBlock {
    pub fn new(id: i32) -> Self {
        LeverBlock { props: BlockProps::new(id, &material::DECORATION, false) }
    }

    /// `checkCanSurvive`: drops when nothing holds it.
    fn check_can_survive(&self, level: &mut Level, x: i32, y: i32, z: i32) -> bool {
        if !self.may_place(level, x, y, z) {
            let data = level.get_data(x, y, z);
            self.spawn_resources(level, x, y, z, data);
            level.set_tile(x, y, z, 0);
            false
        } else {
            true
        }
    }
}

impl Block for LeverBlock {
    block_props!();

    fn may_place_on_face(&self, level: &Level, x: i32, y: i32, z: i32, face: i32) -> bool {
        face == 1 && level.is_solid_tile(x, y - 1, z)
            || face == 2 && level.is_solid_tile(x, y, z + 1)
            || face == 3 && level.is_solid_tile(x, y, z - 1)
            || face == 4 && level.is_solid_tile(x + 1, y, z)
            || face == 5 && level.is_solid_tile(x - 1, y, z)
    }

    fn may_place(&self, level: &Level, x: i32, y: i32, z: i32) -> bool {
        level.is_solid_tile(x - 1, y, z)
            || level.is_solid_tile(x + 1, y, z)
            || level.is_solid_tile(x, y, z - 1)
            || level.is_solid_tile(x, y, z + 1)
            || level.is_solid_tile(x, y - 1, z)
    }

    /// On the face it was placed against: on the floor one of two ways round, at random. Nothing holding it, it drops.
    fn set_placed_on_face(&self, level: &mut Level, x: i32, y: i32, z: i32, face: i32) {
        let pressed = level.get_data(x, y, z) & 8;
        let mut dir = -1;
        if face == 1 && level.is_solid_tile(x, y - 1, z) {
            dir = 5 + level.random.next_int_bounded(2);
        }
        if face == 2 && level.is_solid_tile(x, y, z + 1) {
            dir = 4;
        }
        if face == 3 && level.is_solid_tile(x, y, z - 1) {
            dir = 3;
        }
        if face == 4 && level.is_solid_tile(x + 1, y, z) {
            dir = 2;
        }
        if face == 5 && level.is_solid_tile(x - 1, y, z) {
            dir = 1;
        }
        if dir == -1 {
            let data = level.get_data(x, y, z);
            self.spawn_resources(level, x, y, z, data);
            level.set_tile(x, y, z, 0);
        } else {
            level.set_data(x, y, z, dir + pressed);
        }
    }

    fn neighbor_changed(&self, level: &mut Level, x: i32, y: i32, z: i32, _type: i32) {
        if self.check_can_survive(level, x, y, z) {
            let dir = level.get_data(x, y, z) & 7;
            let replace = !level.is_solid_tile(x - 1, y, z) && dir == 1
                || !level.is_solid_tile(x + 1, y, z) && dir == 2
                || !level.is_solid_tile(x, y, z - 1) && dir == 3
                || !level.is_solid_tile(x, y, z + 1) && dir == 4
                || !level.is_solid_tile(x, y - 1, z) && dir == 5
                || !level.is_solid_tile(x, y - 1, z) && dir == 6;
            if replace {
                let data = level.get_data(x, y, z);
                self.spawn_resources(level, x, y, z, data);
                level.set_tile(x, y, z, 0);
            }
        }
    }

    fn attack(&self, level: &mut Level, x: i32, y: i32, z: i32, player: &mut dyn Entity) {
        self.use_(level, x, y, z, player);
    }

    /// Flips it.
    fn use_(&self, level: &mut Level, x: i32, y: i32, z: i32, _player: &mut dyn Entity) -> bool {
        if level.is_online {
            return true;
        }
        let data = level.get_data(x, y, z);
        let dir = data & 7;
        let open = 8 - (data & 8);
        level.set_data(x, y, z, dir + open);
        level.set_tiles_dirty(x, y, z, x, y, z);
        let pitch = if open > 0 { 0.6 } else { 0.5 };
        level.play_sound(x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5, "random.click", 0.3, pitch);
        update_attached(level, self.props.id, x, y, z, dir);
        true
    }

    fn on_remove(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        let data = level.get_data(x, y, z);
        if (data & 8) > 0 {
            update_attached(level, self.props.id, x, y, z, data & 7);
        }
    }

    fn get_signal(&self, level: &Level, x: i32, y: i32, z: i32, _dir: i32) -> bool {
        (level.get_data(x, y, z) & 8) > 0
    }

    /// On, it powers the block it is on.
    fn get_direct_signal(&self, level: &Level, x: i32, y: i32, z: i32, dir: i32) -> bool {
        let data = level.get_data(x, y, z);
        if (data & 8) == 0 {
            return false;
        }
        let data2 = data & 7;
        data2 == 6 && dir == 1
            || data2 == 5 && dir == 1
            || data2 == 4 && dir == 2
            || data2 == 3 && dir == 3
            || data2 == 2 && dir == 4
            || data2 == 1 && dir == 5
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
        12
    }

    fn get_shape(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Aabb {
        let dir = level.get_data(x, y, z) & 7;
        let mut r = 0.1875f32;
        if dir == 1 {
            shape(0.0, 0.2, 0.5 - r, r * 2.0, 0.8, 0.5 + r)
        } else if dir == 2 {
            shape(1.0 - r * 2.0, 0.2, 0.5 - r, 1.0, 0.8, 0.5 + r)
        } else if dir == 3 {
            shape(0.5 - r, 0.2, 0.0, 0.5 + r, 0.8, r * 2.0)
        } else if dir == 4 {
            shape(0.5 - r, 0.2, 1.0 - r * 2.0, 0.5 + r, 0.8, 1.0)
        } else {
            r = 0.25;
            shape(0.5 - r, 0.0, 0.5 - r, 0.5 + r, 0.6, 0.5 + r)
        }
    }

    fn is_signal_source(&self) -> bool {
        true
    }
}
