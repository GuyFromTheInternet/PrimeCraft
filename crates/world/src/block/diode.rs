//! `world.level.tile.DiodeTile`: the redstone repeater, off and on. It passes power from its back to its front after
//! a delay of 1-4 redstone ticks (data bits 2-3), facing data & 3.

use super::entity::placer_quarter;
use super::tile_may_place;
use super::{Block, BlockProps, Icon, blocks};
use crate::entity::Entity;
use crate::ids::block as ids;
use crate::ids::item;
use crate::level::Level;
use crate::level::LevelSource;
use crate::material;
use pc_core::Aabb;
use pc_core::JavaRandom;

/// `DiodeTile.TORCH_OFFSETS`: where the renderer puts the moving torch for each delay.
pub const TORCH_OFFSETS: [f64; 4] = [-0.0625, 0.0625, 0.1875, 0.3125];
/// `DiodeTile.DELAY_STEPS`.
pub const DELAY_STEPS: [i32; 4] = [1, 2, 3, 4];

pub struct DiodeBlock {
    props: BlockProps,
    on: bool,
}

impl DiodeBlock {
    pub fn new(id: i32, on: bool) -> Self {
        DiodeBlock {
            props: BlockProps::new(id, &material::DECORATION, false).set_shape(0.0, 0.0, 0.0, 1.0, 0.125, 1.0),
            on,
        }
    }

    pub fn is_on(&self) -> bool {
        self.on
    }

    /// `hasInput`: power at its back, from a powered block or lit wire.
    fn has_input(&self, level: &Level, x: i32, y: i32, z: i32, data: i32) -> bool {
        let wire =
            |x: i32, y: i32, z: i32| level.get_tile(x, y, z) == ids::RED_STONE_DUST && level.get_data(x, y, z) > 0;
        match data & 3 {
            0 => level.get_signal(x, y, z + 1, 3) || wire(x, y, z + 1),
            1 => level.get_signal(x - 1, y, z, 4) || wire(x - 1, y, z),
            2 => level.get_signal(x, y, z - 1, 2) || wire(x, y, z - 1),
            3 => level.get_signal(x + 1, y, z, 5) || wire(x + 1, y, z),
            _ => false,
        }
    }
}

impl Block for DiodeBlock {
    block_props!();

    fn may_place(&self, level: &Level, x: i32, y: i32, z: i32) -> bool {
        level.is_solid_tile(x, y - 1, z) && tile_may_place(level, x, y, z)
    }

    fn can_survive(&self, level: &Level, x: i32, y: i32, z: i32) -> bool {
        level.is_solid_tile(x, y - 1, z)
    }

    /// A lit repeater without input goes off; an unlit one comes on, and is scheduled to go off again if its input
    /// is already gone (a pulse is never shorter than the delay).
    fn tick(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        let data = level.get_data(x, y, z);
        let input = self.has_input(level, x, y, z, data);
        if self.on && !input {
            level.set_tile_and_data(x, y, z, ids::DIODE_OFF, data);
        } else if !self.on {
            level.set_tile_and_data(x, y, z, ids::DIODE_ON, data);
            if !input {
                let delay = (data & 12) >> 2;
                level.add_to_tick_next_tick(x, y, z, ids::DIODE_ON, DELAY_STEPS[delay as usize] * 2);
            }
        }
    }

    fn get_direct_signal(&self, level: &Level, x: i32, y: i32, z: i32, dir: i32) -> bool {
        self.get_signal(level, x, y, z, dir)
    }

    /// Lit, it powers the block in front of it.
    fn get_signal(&self, level: &Level, x: i32, y: i32, z: i32, dir: i32) -> bool {
        if !self.on {
            return false;
        }
        let data2 = level.get_data(x, y, z) & 3;
        data2 == 0 && dir == 3 || data2 == 1 && dir == 4 || data2 == 2 && dir == 2 || data2 == 3 && dir == 5
    }

    /// Drops off a block no longer solid; otherwise schedules the switch its input calls for.
    fn neighbor_changed(&self, level: &mut Level, x: i32, y: i32, z: i32, _type: i32) {
        if !self.can_survive(level, x, y, z) {
            let data = level.get_data(x, y, z);
            self.spawn_resources(level, x, y, z, data);
            level.set_tile(x, y, z, 0);
        } else {
            let data = level.get_data(x, y, z);
            let input = self.has_input(level, x, y, z, data);
            let delay = (data & 12) >> 2;
            if self.on && !input || !self.on && input {
                level.add_to_tick_next_tick(x, y, z, self.props.id, DELAY_STEPS[delay as usize] * 2);
            }
        }
    }

    /// A click steps the delay round 1, 2, 3, 4.
    fn use_(&self, level: &mut Level, x: i32, y: i32, z: i32, _player: &mut dyn Entity) -> bool {
        let data = level.get_data(x, y, z);
        let delay = (data & 12) >> 2;
        let delay = ((delay + 1) << 2) & 12;
        level.set_data(x, y, z, delay | data & 3);
        true
    }

    /// Faces away from the placer, and switches at once if powered already.
    fn set_placed_by(&self, level: &mut Level, x: i32, y: i32, z: i32, by: &mut dyn Entity) {
        let dir = (placer_quarter(by.base().y_rot) + 2) % 4;
        level.set_data(x, y, z, dir);
        if self.has_input(level, x, y, z, dir) {
            level.add_to_tick_next_tick(x, y, z, self.props.id, 1);
        }
    }

    fn on_place(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        let id = self.props.id;
        level.update_neighbors_at(x + 1, y, z, id);
        level.update_neighbors_at(x - 1, y, z, id);
        level.update_neighbors_at(x, y, z + 1, id);
        level.update_neighbors_at(x, y, z - 1, id);
        level.update_neighbors_at(x, y - 1, z, id);
        level.update_neighbors_at(x, y + 1, z, id);
    }

    fn get_resource(&self, _data: i32, _random: &mut JavaRandom) -> i32 {
        item::DIODE
    }

    /// Red dust at one of its two torches.
    fn animate_tick(&self, level: &mut Level, x: i32, y: i32, z: i32, random: &mut JavaRandom) {
        if !self.on {
            return;
        }
        let data = level.get_data(x, y, z);
        let xp = (x as f32 + 0.5) as f64 + (random.next_float() - 0.5) as f64 * 0.2;
        let yp = (y as f32 + 0.4) as f64 + (random.next_float() - 0.5) as f64 * 0.2;
        let zp = (z as f32 + 0.5) as f64 + (random.next_float() - 0.5) as f64 * 0.2;
        let mut xo = 0.0;
        let mut zo = 0.0;
        if random.next_int_bounded(2) == 0 {
            match data & 3 {
                0 => zo = -0.3125,
                1 => xo = 0.3125,
                2 => zo = 0.3125,
                _ => xo = -0.3125,
            }
        } else {
            let delay = ((data & 12) >> 2) as usize;
            match data & 3 {
                0 => zo = TORCH_OFFSETS[delay],
                1 => xo = -TORCH_OFFSETS[delay],
                2 => zo = -TORCH_OFFSETS[delay],
                _ => xo = TORCH_OFFSETS[delay],
            }
        }
        level.add_particle("reddust", xp + xo, yp, zp + zo, 0.0, 0.0, 0.0);
    }

    fn is_cube_shaped(&self) -> bool {
        false
    }

    fn get_texture_data(&self, face: i32, _data: i32) -> Icon {
        if face == 0 {
            let torch = if self.on { ids::NOT_GATE_ON } else { ids::NOT_GATE_OFF };
            blocks().block(torch).get_texture(0)
        } else if face == 1 {
            if self.on { Icon::new("repeater_on") } else { Icon::new("repeater_off") }
        } else {
            blocks().block(ids::STONE_SLAB).get_texture(2)
        }
    }

    fn should_render_face(
        &self,
        _level: &dyn LevelSource,
        _x: i32,
        _y: i32,
        _z: i32,
        face: i32,
        _shape: &Aabb,
    ) -> bool {
        face != 0 && face != 1
    }

    fn get_glow(&self, _level: &dyn LevelSource, _x: i32, _y: i32, _z: i32, _face: i32) -> i32 {
        0
    }

    fn get_render_shape(&self) -> i32 {
        15
    }

    fn get_texture(&self, face: i32) -> Icon {
        self.get_texture_data(face, 0)
    }

    fn is_signal_source(&self) -> bool {
        false
    }

    fn is_solid_render(&self) -> bool {
        false
    }
}
