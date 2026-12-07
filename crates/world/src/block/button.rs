//! `world.level.tile.ButtonTile`: the stone button, on a wall (data & 7 = 1-4), pressed while data bit 8 is set. A
//! press powers it for 20 ticks.
//!
//! Java left the shape alone for other data, so such a button kept whatever shape the last button had; here it has
//! its constructor's shape, the full cube.

use super::{Block, BlockProps, shape};
use crate::entity::Entity;
use crate::level::Level;
use crate::level::LevelSource;
use crate::material;
use pc_core::Aabb;

pub struct ButtonBlock {
    props: BlockProps,
}

impl ButtonBlock {
    pub fn new(id: i32) -> Self {
        ButtonBlock { props: BlockProps::new(id, &material::DECORATION, false).set_ticking(true) }
    }

    /// `findFace`: the first wall beside it (west, east, north, south), or 1.
    fn find_face(&self, level: &Level, x: i32, y: i32, z: i32) -> i32 {
        if level.is_solid_tile(x - 1, y, z) {
            1
        } else if level.is_solid_tile(x + 1, y, z) {
            2
        } else if level.is_solid_tile(x, y, z - 1) {
            3
        } else if level.is_solid_tile(x, y, z + 1) {
            4
        } else {
            1
        }
    }

    /// `checkCanSurvive`: drops when no wall is beside it.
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

impl Block for ButtonBlock {
    block_props!();

    fn may_place_on_face(&self, level: &Level, x: i32, y: i32, z: i32, face: i32) -> bool {
        face == 2 && level.is_solid_tile(x, y, z + 1)
            || face == 3 && level.is_solid_tile(x, y, z - 1)
            || face == 4 && level.is_solid_tile(x + 1, y, z)
            || face == 5 && level.is_solid_tile(x - 1, y, z)
    }

    fn may_place(&self, level: &Level, x: i32, y: i32, z: i32) -> bool {
        level.is_solid_tile(x - 1, y, z)
            || level.is_solid_tile(x + 1, y, z)
            || level.is_solid_tile(x, y, z - 1)
            || level.is_solid_tile(x, y, z + 1)
    }

    fn set_placed_on_face(&self, level: &mut Level, x: i32, y: i32, z: i32, face: i32) {
        let data = level.get_data(x, y, z);
        let pressed = data & 8;
        let dir = if face == 2 && level.is_solid_tile(x, y, z + 1) {
            4
        } else if face == 3 && level.is_solid_tile(x, y, z - 1) {
            3
        } else if face == 4 && level.is_solid_tile(x + 1, y, z) {
            2
        } else if face == 5 && level.is_solid_tile(x - 1, y, z) {
            1
        } else {
            self.find_face(level, x, y, z)
        };
        level.set_data(x, y, z, dir + pressed);
    }

    fn neighbor_changed(&self, level: &mut Level, x: i32, y: i32, z: i32, _type: i32) {
        if self.check_can_survive(level, x, y, z) {
            let dir = level.get_data(x, y, z) & 7;
            let replace = !level.is_solid_tile(x - 1, y, z) && dir == 1
                || !level.is_solid_tile(x + 1, y, z) && dir == 2
                || !level.is_solid_tile(x, y, z - 1) && dir == 3
                || !level.is_solid_tile(x, y, z + 1) && dir == 4;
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

    /// Presses it, if it is not pressed already, and lets it go 20 ticks later.
    fn use_(&self, level: &mut Level, x: i32, y: i32, z: i32, _player: &mut dyn Entity) -> bool {
        let data = level.get_data(x, y, z);
        let dir = data & 7;
        let open = 8 - (data & 8);
        if open == 0 {
            return true;
        }
        level.set_data(x, y, z, dir + open);
        level.set_tiles_dirty(x, y, z, x, y, z);
        level.play_sound(x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5, "random.click", 0.3, 0.6);
        update_attached(level, self.props.id, x, y, z, dir);
        level.add_to_tick_next_tick(x, y, z, self.props.id, self.get_tick_delay());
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

    /// Pressed, it powers the block it is on.
    fn get_direct_signal(&self, level: &Level, x: i32, y: i32, z: i32, dir: i32) -> bool {
        let data = level.get_data(x, y, z);
        if (data & 8) == 0 {
            return false;
        }
        let data2 = data & 7;
        data2 == 5 && dir == 1
            || data2 == 4 && dir == 2
            || data2 == 3 && dir == 3
            || data2 == 2 && dir == 4
            || data2 == 1 && dir == 5
    }

    /// Lets go.
    fn tick(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        if level.is_online {
            return;
        }
        let data = level.get_data(x, y, z);
        if (data & 8) != 0 {
            level.set_data(x, y, z, data & 7);
            update_attached(level, self.props.id, x, y, z, data & 7);
            level.play_sound(x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5, "random.click", 0.3, 0.5);
            level.set_tiles_dirty(x, y, z, x, y, z);
        }
    }

    fn get_aabb(&self, _level: &dyn LevelSource, _x: i32, _y: i32, _z: i32) -> Option<Aabb> {
        None
    }

    fn get_tick_delay(&self) -> i32 {
        20
    }

    fn is_solid_render(&self) -> bool {
        false
    }

    fn is_cube_shaped(&self) -> bool {
        false
    }

    fn get_shape(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Aabb {
        let data = level.get_data(x, y, z);
        let dir = data & 7;
        let pressed = (data & 8) > 0;
        let y0 = 0.375f32;
        let y1 = 0.625f32;
        let r = 0.1875f32;
        let d = if pressed { 0.0625f32 } else { 0.125f32 };
        match dir {
            1 => shape(0.0, y0, 0.5 - r, d, y1, 0.5 + r),
            2 => shape(1.0 - d, y0, 0.5 - r, 1.0, y1, 0.5 + r),
            3 => shape(0.5 - r, y0, 0.0, 0.5 + r, y1, d),
            4 => shape(0.5 - r, y0, 1.0 - d, 0.5 + r, y1, 1.0),
            _ => self.props.shape,
        }
    }

    fn is_signal_source(&self) -> bool {
        true
    }

    fn get_default_shape(&self) -> Aabb {
        let x = 0.1875f32;
        let y = 0.125f32;
        let z = 0.125f32;
        shape(0.5 - x, 0.5 - y, 0.5 - z, 0.5 + x, 0.5 + y, 0.5 + z)
    }
}

/// The updates a button or lever sends when it switches: its own neighbours, then those of the block it is on (`dir`
/// 1-4 a wall, anything else the floor).
pub fn update_attached(level: &mut Level, id: i32, x: i32, y: i32, z: i32, dir: i32) {
    level.update_neighbors_at(x, y, z, id);
    match dir {
        1 => level.update_neighbors_at(x - 1, y, z, id),
        2 => level.update_neighbors_at(x + 1, y, z, id),
        3 => level.update_neighbors_at(x, y, z - 1, id),
        4 => level.update_neighbors_at(x, y, z + 1, id),
        _ => level.update_neighbors_at(x, y - 1, z, id),
    }
}
