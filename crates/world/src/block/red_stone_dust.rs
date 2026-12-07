//! `world.level.tile.RedStoneDustTile`: redstone wire, which carries power from 15 down by one a block, up and down
//! steps, and updates its neighbours when it turns on or off. `shouldSignal` and `toUpdate` (a `HashSet`, kept in
//! Java's order) live in the level's [`crate::level::BlockRuntime`].

use super::{Block, BlockProps, Icon};
use crate::ids::item;
use crate::level::Level;
use crate::level::LevelSource;
use crate::material;
use pc_core::Aabb;
use pc_core::JavaRandom;
use pc_core::pos::BlockPos;

pub struct RedStoneDustBlock {
    props: BlockProps,
}

impl RedStoneDustBlock {
    pub fn new(id: i32) -> Self {
        RedStoneDustBlock {
            props: BlockProps::new(id, &material::DECORATION, false).set_shape(0.0, 0.0, 0.0, 1.0, 0.0625, 1.0),
        }
    }

    /// `iconLine`: the straight wire.
    pub fn icon_line(&self) -> Icon {
        Icon::new("redstone_dust_line")
    }

    /// `iconCrossOverlay`.
    pub fn icon_cross_overlay(&self) -> Icon {
        Icon::new("redstone_dust_cross_overlay")
    }

    /// `iconLineOverlay`.
    pub fn icon_line_overlay(&self) -> Icon {
        Icon::new("redstone_dust_line_overlay")
    }

    /// `updatePowerStrength(level, x, y, z)`: works out the power through the wire from here, then updates the
    /// neighbours of every block it marked, in the set's order.
    fn update_power_strength(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        self.update_power_strength_from(level, x, y, z, x, y, z);
        let near_chunks: Vec<BlockPos> = level.block_runtime.dust_to_update.keys().collect();
        level.block_runtime.dust_to_update.clear();
        for p in near_chunks {
            level.update_neighbors_at(p.x, p.y, p.z, self.props.id);
        }
    }

    /// `updatePowerStrength(level, x, y, z, xFrom, yFrom, zFrom)`: the power here is 15 when the block is powered
    /// (the wire's own signal not counting), or one less than the strongest wire beside it, a step up or a step down,
    /// not looking back where the change came from. When it changes, the wire around follows, and a wire turning on
    /// or off marks itself and its six neighbours.
    fn update_power_strength_from(
        &self,
        level: &mut Level,
        x: i32,
        y: i32,
        z: i32,
        x_from: i32,
        y_from: i32,
        z_from: i32,
    ) {
        let data = level.get_data(x, y, z);
        let mut target = 0;
        level.block_runtime.dust_should_signal = false;
        let signal = level.has_neighbor_signal(x, y, z);
        level.block_runtime.dust_should_signal = true;
        if signal {
            target = 15;
        } else {
            for i in 0..4 {
                let mut xt = x;
                let mut zt = z;
                if i == 0 {
                    xt -= 1;
                }
                if i == 1 {
                    xt += 1;
                }
                if i == 2 {
                    zt -= 1;
                }
                if i == 3 {
                    zt += 1;
                }
                if xt != x_from || y != y_from || zt != z_from {
                    target = self.check_target(level, xt, y, zt, target);
                }
                if level.is_solid_tile(xt, y, zt) && !level.is_solid_tile(x, y + 1, z) {
                    if xt != x_from || y + 1 != y_from || zt != z_from {
                        target = self.check_target(level, xt, y + 1, zt, target);
                    }
                } else if !level.is_solid_tile(xt, y, zt) && (xt != x_from || y - 1 != y_from || zt != z_from) {
                    target = self.check_target(level, xt, y - 1, zt, target);
                }
            }
            if target > 0 {
                target -= 1;
            } else {
                target = 0;
            }
        }
        if data != target {
            level.no_neighbor_update = true;
            level.set_data(x, y, z, target);
            level.set_tiles_dirty(x, y, z, x, y, z);
            level.no_neighbor_update = false;
            for i in 0..4 {
                let mut x2 = x;
                let mut z2 = z;
                let mut y2 = y - 1;
                if i == 0 {
                    x2 -= 1;
                }
                if i == 1 {
                    x2 += 1;
                }
                if i == 2 {
                    z2 -= 1;
                }
                if i == 3 {
                    z2 += 1;
                }
                if level.is_solid_tile(x2, y, z2) {
                    y2 += 2;
                }
                let mut old = self.check_target(level, x2, y, z2, -1);
                target = level.get_data(x, y, z);
                if target > 0 {
                    target -= 1;
                }
                if old >= 0 && old != target {
                    self.update_power_strength_from(level, x2, y, z2, x, y, z);
                }
                old = self.check_target(level, x2, y2, z2, -1);
                target = level.get_data(x, y, z);
                if target > 0 {
                    target -= 1;
                }
                if old >= 0 && old != target {
                    self.update_power_strength_from(level, x2, y2, z2, x, y, z);
                }
            }
            if data == 0 || target == 0 {
                let set = &mut level.block_runtime.dust_to_update;
                for p in [
                    (x, y, z),
                    (x - 1, y, z),
                    (x + 1, y, z),
                    (x, y - 1, z),
                    (x, y + 1, z),
                    (x, y, z - 1),
                    (x, y, z + 1),
                ] {
                    set.insert(BlockPos::new(p.0, p.1, p.2), ());
                }
            }
        }
    }

    /// `checkCornerChangeAt`: wire here updates its neighbours and theirs.
    fn check_corner_change_at(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        if level.get_tile(x, y, z) == self.props.id {
            let id = self.props.id;
            level.update_neighbors_at(x, y, z, id);
            level.update_neighbors_at(x - 1, y, z, id);
            level.update_neighbors_at(x + 1, y, z, id);
            level.update_neighbors_at(x, y, z - 1, id);
            level.update_neighbors_at(x, y, z + 1, id);
            level.update_neighbors_at(x, y - 1, z, id);
            level.update_neighbors_at(x, y + 1, z, id);
        }
    }

    /// The corner checks of `onPlace` and `onRemove`: the wire beside it, and the wire a step up or down from that.
    fn check_corners(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        self.check_corner_change_at(level, x - 1, y, z);
        self.check_corner_change_at(level, x + 1, y, z);
        self.check_corner_change_at(level, x, y, z - 1);
        self.check_corner_change_at(level, x, y, z + 1);
        if level.is_solid_tile(x - 1, y, z) {
            self.check_corner_change_at(level, x - 1, y + 1, z);
        } else {
            self.check_corner_change_at(level, x - 1, y - 1, z);
        }
        if level.is_solid_tile(x + 1, y, z) {
            self.check_corner_change_at(level, x + 1, y + 1, z);
        } else {
            self.check_corner_change_at(level, x + 1, y - 1, z);
        }
        if level.is_solid_tile(x, y, z - 1) {
            self.check_corner_change_at(level, x, y + 1, z - 1);
        } else {
            self.check_corner_change_at(level, x, y - 1, z - 1);
        }
        if level.is_solid_tile(x, y, z + 1) {
            self.check_corner_change_at(level, x, y + 1, z + 1);
        } else {
            self.check_corner_change_at(level, x, y - 1, z + 1);
        }
    }

    /// `checkTarget`: the larger of `odds` and the power of the wire here, if wire.
    fn check_target(&self, level: &Level, x: i32, y: i32, z: i32, odds: i32) -> i32 {
        if level.get_tile(x, y, z) != self.props.id {
            return odds;
        }
        let f = level.get_data(x, y, z);
        if f > odds { f } else { odds }
    }
}

impl Block for RedStoneDustBlock {
    block_props!();

    fn may_place(&self, level: &Level, x: i32, y: i32, z: i32) -> bool {
        level.is_solid_tile(x, y - 1, z)
    }

    fn on_place(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        if !level.is_online {
            self.update_power_strength(level, x, y, z);
            level.update_neighbors_at(x, y + 1, z, self.props.id);
            level.update_neighbors_at(x, y - 1, z, self.props.id);
            self.check_corners(level, x, y, z);
        }
    }

    fn on_remove(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        if !level.is_online {
            level.update_neighbors_at(x, y + 1, z, self.props.id);
            level.update_neighbors_at(x, y - 1, z, self.props.id);
            self.update_power_strength(level, x, y, z);
            self.check_corners(level, x, y, z);
        }
    }

    /// Drops off a block that is no longer solid; otherwise works out its power again.
    fn neighbor_changed(&self, level: &mut Level, x: i32, y: i32, z: i32, _type: i32) {
        if !level.is_online {
            let face = level.get_data(x, y, z);
            if !self.may_place(level, x, y, z) {
                self.spawn_resources(level, x, y, z, face);
                level.set_tile(x, y, z, 0);
            } else {
                self.update_power_strength(level, x, y, z);
            }
        }
    }

    fn get_resource(&self, _data: i32, _random: &mut JavaRandom) -> i32 {
        item::RED_STONE
    }

    fn get_direct_signal(&self, level: &Level, x: i32, y: i32, z: i32, dir: i32) -> bool {
        if !level.block_runtime.dust_should_signal { false } else { self.get_signal(level, x, y, z, dir) }
    }

    /// Powered wire powers the block below it, and the side it points into: every side if it points nowhere, or the
    /// one it runs straight into.
    fn get_signal(&self, level: &Level, x: i32, y: i32, z: i32, dir: i32) -> bool {
        if !level.block_runtime.dust_should_signal {
            return false;
        }
        if level.get_data(x, y, z) == 0 {
            return false;
        }
        if dir == 1 {
            return true;
        }
        let mut w = should_connect_to(level, x - 1, y, z, 1)
            || !level.is_solid_tile(x - 1, y, z) && should_connect_to(level, x - 1, y - 1, z, -1);
        let mut e = should_connect_to(level, x + 1, y, z, 3)
            || !level.is_solid_tile(x + 1, y, z) && should_connect_to(level, x + 1, y - 1, z, -1);
        let mut n = should_connect_to(level, x, y, z - 1, 2)
            || !level.is_solid_tile(x, y, z - 1) && should_connect_to(level, x, y - 1, z - 1, -1);
        let mut s = should_connect_to(level, x, y, z + 1, 0)
            || !level.is_solid_tile(x, y, z + 1) && should_connect_to(level, x, y - 1, z + 1, -1);
        if !level.is_solid_tile(x, y + 1, z) {
            if level.is_solid_tile(x - 1, y, z) && should_connect_to(level, x - 1, y + 1, z, -1) {
                w = true;
            }
            if level.is_solid_tile(x + 1, y, z) && should_connect_to(level, x + 1, y + 1, z, -1) {
                e = true;
            }
            if level.is_solid_tile(x, y, z - 1) && should_connect_to(level, x, y + 1, z - 1, -1) {
                n = true;
            }
            if level.is_solid_tile(x, y, z + 1) && should_connect_to(level, x, y + 1, z + 1, -1) {
                s = true;
            }
        }
        !n && !e && !w && !s && (2..=5).contains(&dir)
            || dir == 2 && n && !w && !e
            || dir == 3 && s && !w && !e
            || dir == 4 && w && !n && !s
            || dir == 5 && e && !n && !s
    }

    /// Red dust over powered wire, redder the stronger.
    fn animate_tick(&self, level: &mut Level, x: i32, y: i32, z: i32, random: &mut JavaRandom) {
        let data = level.get_data(x, y, z);
        if data > 0 {
            let xp = x as f64 + 0.5 + (random.next_float() as f64 - 0.5) * 0.2;
            let yp = (y as f32 + 0.0625f32) as f64;
            let zp = z as f64 + 0.5 + (random.next_float() as f64 - 0.5) * 0.2;
            let pow = data as f32 / 15.0;
            let xd = pow * 0.6 + 0.4;
            let mut yd = pow * pow * 0.7 - 0.5;
            let mut zd = pow * pow * 0.6 - 0.7;
            if yd < 0.0 {
                yd = 0.0;
            }
            if zd < 0.0 {
                zd = 0.0;
            }
            level.add_particle("reddust", xp, yp, zp, xd as f64, yd as f64, zd as f64);
        }
    }

    fn get_texture(&self, _face: i32) -> Icon {
        Icon::new("redstone_dust_cross")
    }

    fn get_texture_data(&self, _face: i32, _data: i32) -> Icon {
        Icon::new("redstone_dust_cross")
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
        5
    }

    fn get_color_at(&self, _level: &dyn LevelSource, _x: i32, _y: i32, _z: i32) -> i32 {
        8388608
    }

    /// Java returned the field `shouldSignal`, which is `false` only inside the wire's own power update, where
    /// nothing asks this. So it is `true`.
    fn is_signal_source(&self) -> bool {
        true
    }
}

/// `RedStoneDustTile.shouldConnectTo`: whether wire at a neighbour of (x, y, z) reaches toward it: other wire, any
/// signal source, and a repeater facing along `direction` (-1 for none).
pub fn should_connect_to(level: &dyn LevelSource, x: i32, y: i32, z: i32, direction: i32) -> bool {
    let tile = level.get_tile(x, y, z);
    if tile == crate::ids::block::RED_STONE_DUST {
        return true;
    }
    if tile == 0 {
        return false;
    }
    if super::blocks().get(tile).is_some_and(|b| b.is_signal_source()) {
        return true;
    }
    if tile != crate::ids::block::DIODE_OFF && tile != crate::ids::block::DIODE_ON {
        return false;
    }
    let data = level.get_data(x, y, z);
    direction == pc_core::direction::DIRECTION_OPPOSITE[(data & 3) as usize]
}
