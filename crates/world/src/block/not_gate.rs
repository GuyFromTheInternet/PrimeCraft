//! `world.level.tile.NotGateTile`: the redstone torch, off and on, a torch with a dust-red top. It turns off when the
//! block it hangs on is powered, two ticks later, and burns out for a while when toggled eight times within 100
//! ticks (`recentToggles`, which the level keeps: [`crate::level::BlockRuntime::not_gate_recent_toggles`]).

use super::torch::{torch_may_place, torch_neighbor_changed, torch_on_place, torch_set_placed_on_face};
use super::torch::{torch_props, torch_shape_methods};
use super::{Block, BlockProps, Icon, blocks};
use crate::ids::block as tile;
use crate::level::Level;
use crate::level::block_runtime::NotGateToggle;
use pc_core::JavaRandom;

pub struct NotGateBlock {
    props: BlockProps,
    on: bool,
}

impl NotGateBlock {
    pub fn new(id: i32, on: bool) -> Self {
        NotGateBlock { props: torch_props(id).set_ticking(true), on }
    }

    pub fn is_on(&self) -> bool {
        self.on
    }

    /// `isToggledTooFrequently`: eight toggles of this torch on the list (after adding this one, with `add`).
    fn is_toggled_too_frequently(&self, level: &mut Level, x: i32, y: i32, z: i32, add: bool) -> bool {
        if add {
            let when = level.get_tick_time();
            level.block_runtime.not_gate_recent_toggles.push(NotGateToggle { x, y, z, when });
        }
        let mut count = 0;
        for toggle in &level.block_runtime.not_gate_recent_toggles {
            if toggle.x == x && toggle.y == y && toggle.z == z {
                count += 1;
                if count >= 8 {
                    return true;
                }
            }
        }
        false
    }

    /// `hasNeighborSignal`: the block it hangs on (or stands on) is powered.
    fn has_neighbor_signal(&self, level: &Level, x: i32, y: i32, z: i32) -> bool {
        let data = level.get_data(x, y, z);
        data == 5 && level.get_signal(x, y - 1, z, 0)
            || data == 3 && level.get_signal(x, y, z - 1, 2)
            || data == 4 && level.get_signal(x, y, z + 1, 3)
            || data == 1 && level.get_signal(x - 1, y, z, 4)
            || data == 2 && level.get_signal(x + 1, y, z, 5)
    }

    /// The six neighbours of a lit torch hear of it.
    fn update_neighbors(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        let id = self.props.id;
        level.update_neighbors_at(x, y - 1, z, id);
        level.update_neighbors_at(x, y + 1, z, id);
        level.update_neighbors_at(x - 1, y, z, id);
        level.update_neighbors_at(x + 1, y, z, id);
        level.update_neighbors_at(x, y, z - 1, id);
        level.update_neighbors_at(x, y, z + 1, id);
    }
}

impl Block for NotGateBlock {
    block_props!();
    torch_shape_methods!();

    fn may_place(&self, level: &Level, x: i32, y: i32, z: i32) -> bool {
        torch_may_place(level, x, y, z)
    }

    fn set_placed_on_face(&self, level: &mut Level, x: i32, y: i32, z: i32, face: i32) {
        torch_set_placed_on_face(level, x, y, z, face);
    }

    /// A torch without a direction finds one; a lit one tells its neighbours.
    fn on_place(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        if level.get_data(x, y, z) == 0 {
            torch_on_place(self, level, x, y, z);
        }
        if self.on {
            self.update_neighbors(level, x, y, z);
        }
    }

    fn on_remove(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        if self.on {
            self.update_neighbors(level, x, y, z);
        }
    }

    /// Lit, it powers every side but the block it hangs on.
    fn get_signal(&self, level: &Level, x: i32, y: i32, z: i32, dir: i32) -> bool {
        if !self.on {
            return false;
        }
        let data = level.get_data(x, y, z);
        !(data == 5 && dir == 1
            || data == 3 && dir == 3
            || data == 4 && dir == 2
            || data == 1 && dir == 5
            || data == 2 && dir == 4)
    }

    /// Drops the toggles older than 100 ticks, then turns off when powered (fizzing out when toggled too often), or
    /// on when not, unless burnt out.
    fn tick(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        let signal = self.has_neighbor_signal(level, x, y, z);
        let now = level.get_tick_time();
        let toggles = &mut level.block_runtime.not_gate_recent_toggles;
        while !toggles.is_empty() && now - toggles[0].when > 100 {
            toggles.remove(0);
        }
        if self.on {
            if signal {
                let data = level.get_data(x, y, z);
                level.set_tile_and_data(x, y, z, tile::NOT_GATE_OFF, data);
                if self.is_toggled_too_frequently(level, x, y, z, true) {
                    let pitch = 2.6f32 + (level.random.next_float() - level.random.next_float()) * 0.8;
                    let (sx, sy, sz) = ((x as f32 + 0.5) as f64, (y as f32 + 0.5) as f64, (z as f32 + 0.5) as f64);
                    level.play_sound(sx, sy, sz, "random.fizz", 0.5, pitch);
                    for _ in 0..5 {
                        let xx = x as f64 + level.random.next_double() * 0.6 + 0.2;
                        let yy = y as f64 + level.random.next_double() * 0.6 + 0.2;
                        let zz = z as f64 + level.random.next_double() * 0.6 + 0.2;
                        level.add_particle("smoke", xx, yy, zz, 0.0, 0.0, 0.0);
                    }
                }
            }
        } else if !signal && !self.is_toggled_too_frequently(level, x, y, z, false) {
            let data = level.get_data(x, y, z);
            level.set_tile_and_data(x, y, z, tile::NOT_GATE_ON, data);
        }
    }

    /// A torch's check that it still hangs on something, then a tick in two.
    fn neighbor_changed(&self, level: &mut Level, x: i32, y: i32, z: i32, _type: i32) {
        torch_neighbor_changed(self, level, x, y, z);
        level.add_to_tick_next_tick(x, y, z, self.props.id, self.get_tick_delay());
    }

    /// It powers the block above it strongly.
    fn get_direct_signal(&self, level: &Level, x: i32, y: i32, z: i32, dir: i32) -> bool {
        if dir == 0 { self.get_signal(level, x, y, z, dir) } else { false }
    }

    fn get_resource(&self, _data: i32, _random: &mut JavaRandom) -> i32 {
        tile::NOT_GATE_ON
    }

    /// Red dust at the tip of a lit torch.
    fn animate_tick(&self, level: &mut Level, x: i32, y: i32, z: i32, random: &mut JavaRandom) {
        if !self.on {
            return;
        }
        let dir = level.get_data(x, y, z);
        // `x + 0.5F` is a float sum; the jitter is added in double.
        let xp = (x as f32 + 0.5) as f64 + (random.next_float() - 0.5) as f64 * 0.2;
        let yp = (y as f32 + 0.7) as f64 + (random.next_float() - 0.5) as f64 * 0.2;
        let zp = (z as f32 + 0.5) as f64 + (random.next_float() - 0.5) as f64 * 0.2;
        let h = 0.22f32 as f64;
        let r = 0.27f32 as f64;
        let (px, py, pz) = match dir {
            1 => (xp - r, yp + h, zp),
            2 => (xp + r, yp + h, zp),
            3 => (xp, yp + h, zp - r),
            4 => (xp, yp + h, zp + r),
            _ => (xp, yp, zp),
        };
        level.add_particle("reddust", px, py, pz, 0.0, 0.0, 0.0);
    }

    fn get_texture_data(&self, face: i32, data: i32) -> Icon {
        if face == 1 {
            blocks().block(crate::ids::block::RED_STONE_DUST).get_texture_data(face, data)
        } else {
            self.get_texture(face)
        }
    }

    fn get_tick_delay(&self) -> i32 {
        2
    }

    fn is_signal_source(&self) -> bool {
        true
    }
}
