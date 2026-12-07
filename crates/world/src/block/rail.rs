//! `world.level.tile.RailTile`: rails, the plain kind (which also curves) and the straight-only powered and detector
//! rails. A rail placed or changed lays itself out toward the rails around it (`RailTile.Rail`), and a powered rail
//! takes power from up to eight powered rails along its line.

use super::{Block, BlockProps, Icon, blocks, shape};
use crate::ids::block as ids;
use crate::level::{Level, LevelSource};
use crate::material;
use pc_core::Aabb;
use pc_core::pos::BlockPos;

pub struct RailBlock {
    props: BlockProps,
    straight_only: bool,
}

impl RailBlock {
    pub fn new(id: i32, straight_only: bool) -> Self {
        RailBlock { props: rail_props(id), straight_only }
    }

    pub fn is_straight_only(&self) -> bool {
        self.straight_only
    }

    fn straight_only(&self) -> bool {
        self.straight_only
    }
}

/// The `RailTile` constructor.
pub fn rail_props(id: i32) -> BlockProps {
    BlockProps::new(id, &material::DECORATION, false).set_shape(0.0, 0.0, 0.0, 1.0, 0.125, 1.0)
}

/// `RailTile.updateShape`: sloped rails (data 2-5) stand higher.
pub fn rail_shape(data: i32) -> Aabb {
    if (2..=5).contains(&data) { shape(0.0, 0.0, 0.0, 1.0, 0.625, 1.0) } else { shape(0.0, 0.0, 0.0, 1.0, 0.125, 1.0) }
}

/// `RailTile.getTexture(face, data)`. `iconAlt` is `_turned` for the plain rail, `_powered` for the golden rail and
/// the plain icon for the detector rail.
pub fn rail_get_texture_data(props: &BlockProps, straight_only: bool, data: i32) -> Icon {
    if straight_only {
        if props.id == ids::GOLDEN_RAIL && (data & 8) != 0 {
            return Icon::new("rail_golden_powered");
        }
    } else if data >= 6 {
        return Icon::new("rail_normal_turned");
    }
    props.icon()
}

/// Implements `RailTile`'s overrides of the shape methods, for it and the detector rail.
macro_rules! rail_shape_methods {
    () => {
        fn get_aabb(
            &self,
            _level: &dyn $crate::level::LevelSource,
            _x: i32,
            _y: i32,
            _z: i32,
        ) -> Option<pc_core::Aabb> {
            None
        }

        fn is_solid_render(&self) -> bool {
            false
        }

        fn get_shape(&self, level: &dyn $crate::level::LevelSource, x: i32, y: i32, z: i32) -> pc_core::Aabb {
            $crate::block::rail::rail_shape(level.get_data(x, y, z))
        }

        fn is_cube_shaped(&self) -> bool {
            false
        }

        fn get_render_shape(&self) -> i32 {
            9
        }

        fn get_piston_reaction(&self) -> i32 {
            0
        }
    };
}
pub(crate) use rail_shape_methods;

/// Implements `RailTile`'s `mayPlace`, `onPlace` and `neighborChanged`, for it and the detector rail. The block has
/// a method `straight_only()`.
macro_rules! rail_methods {
    () => {
        fn may_place(&self, level: &$crate::level::Level, x: i32, y: i32, z: i32) -> bool {
            $crate::block::rail::rail_may_place(level, x, y, z)
        }

        fn on_place(&self, level: &mut $crate::level::Level, x: i32, y: i32, z: i32) {
            if !level.is_online {
                $crate::block::rail::update_dir(level, x, y, z, true);
            }
        }

        fn neighbor_changed(&self, level: &mut $crate::level::Level, x: i32, y: i32, z: i32, type_: i32) {
            $crate::block::rail::rail_neighbor_changed(self, self.straight_only(), level, x, y, z, type_);
        }
    };
}
pub(crate) use rail_methods;

/// `RailTile.isRailTile(tile)`.
pub fn is_rail_id(tile: i32) -> bool {
    tile == ids::RAIL || tile == ids::GOLDEN_RAIL || tile == ids::DETECTOR_RAIL
}

/// `RailTile.isRailTile(level, x, y, z)`.
pub fn is_rail_tile(level: &Level, x: i32, y: i32, z: i32) -> bool {
    is_rail_id(level.get_tile(x, y, z))
}

/// `RailTile.mayPlace`: on a solid block.
pub fn rail_may_place(level: &Level, x: i32, y: i32, z: i32) -> bool {
    level.is_solid_tile(x, y - 1, z)
}

/// `RailTile.neighborChanged`: a rail drops when the block under it goes, or a slope loses the block it climbs. A
/// powered rail follows the power at it, above it or along its line; a plain rail with three rails around it lays
/// itself out again when a signal source beside it changes.
pub fn rail_neighbor_changed<B: Block + ?Sized>(
    b: &B,
    straight_only: bool,
    level: &mut Level,
    x: i32,
    y: i32,
    z: i32,
    type_: i32,
) {
    if level.is_online {
        return;
    }
    let id = b.props().id;
    let data = level.get_data(x, y, z);
    let mut dir = data;
    if straight_only {
        dir &= 7;
    }
    let remove = !level.is_solid_tile(x, y - 1, z)
        || dir == 2 && !level.is_solid_tile(x + 1, y, z)
        || dir == 3 && !level.is_solid_tile(x - 1, y, z)
        || dir == 4 && !level.is_solid_tile(x, y, z - 1)
        || dir == 5 && !level.is_solid_tile(x, y, z + 1);
    if remove {
        let data = level.get_data(x, y, z);
        b.spawn_resources(level, x, y, z, data);
        level.set_tile(x, y, z, 0);
    } else if id == ids::GOLDEN_RAIL {
        let mut signal = level.has_neighbor_signal(x, y, z) || level.has_neighbor_signal(x, y + 1, z);
        signal = signal || find_power(level, x, y, z, data, true, 0) || find_power(level, x, y, z, data, false, 0);
        let mut changed = false;
        if signal && (data & 8) == 0 {
            level.set_data(x, y, z, dir | 8);
            changed = true;
        } else if !signal && (data & 8) != 0 {
            level.set_data(x, y, z, dir);
            changed = true;
        }
        if changed {
            level.update_neighbors_at(x, y - 1, z, id);
            if dir == 2 || dir == 3 || dir == 4 || dir == 5 {
                level.update_neighbors_at(x, y + 1, z, id);
            }
        }
    } else if type_ > 0
        && blocks().get(type_).is_some_and(|t| t.is_signal_source())
        && !straight_only
        && Rail::new(level, x, y, z).count_potential_connections(level) == 3
    {
        update_dir(level, x, y, z, false);
    }
}

/// `updateDir`: lays the rail at `(x, y, z)` out toward the rails around it; `first` when it was just placed.
pub fn update_dir(level: &mut Level, x: i32, y: i32, z: i32, first: bool) {
    if !level.is_online {
        let mut rail = Rail::new(level, x, y, z);
        let signal = level.has_neighbor_signal(x, y, z);
        rail.place(level, signal, first);
    }
}

/// `findPower`: whether the powered rail next along the line from `(x, y, z)` (forward or back) is powered, from
/// a signal or, recursively, along the line, at most eight rails away.
fn find_power(level: &Level, x: i32, y: i32, z: i32, data: i32, forward: bool, search_depth: i32) -> bool {
    if search_depth >= 8 {
        return false;
    }
    let (mut x, mut y, mut z) = (x, y, z);
    let mut dir = data & 7;
    let mut check_below = true;
    match dir {
        0 => {
            if forward {
                z += 1;
            } else {
                z -= 1;
            }
        }
        1 => {
            if forward {
                x -= 1;
            } else {
                x += 1;
            }
        }
        2 => {
            if forward {
                x -= 1;
            } else {
                x += 1;
                y += 1;
                check_below = false;
            }
            dir = 1;
        }
        3 => {
            if forward {
                x -= 1;
                y += 1;
                check_below = false;
            } else {
                x += 1;
            }
            dir = 1;
        }
        4 => {
            if forward {
                z += 1;
            } else {
                z -= 1;
                y += 1;
                check_below = false;
            }
            dir = 0;
        }
        5 => {
            if forward {
                z += 1;
                y += 1;
                check_below = false;
            } else {
                z -= 1;
            }
            dir = 0;
        }
        _ => {}
    }
    is_powered_rail(level, x, y, z, forward, search_depth, dir)
        || check_below && is_powered_rail(level, x, y - 1, z, forward, search_depth, dir)
}

/// `isPoweredRail`: a powered rail here, lying along `dir`, that is on and either powered itself or fed along its
/// line.
fn is_powered_rail(level: &Level, x: i32, y: i32, z: i32, forward: bool, search_depth: i32, dir: i32) -> bool {
    if level.get_tile(x, y, z) != ids::GOLDEN_RAIL {
        return false;
    }
    let data = level.get_data(x, y, z);
    let my_dir = data & 7;
    if dir == 1 && (my_dir == 0 || my_dir == 4 || my_dir == 5) {
        return false;
    }
    if dir == 0 && (my_dir == 1 || my_dir == 2 || my_dir == 3) {
        return false;
    }
    if (data & 8) != 0 {
        if !level.has_neighbor_signal(x, y, z) && !level.has_neighbor_signal(x, y + 1, z) {
            return find_power(level, x, y, z, data, forward, search_depth + 1);
        }
        return true;
    }
    false
}

/// `RailTile.Rail`: a rail and the places it connects to, for laying it out.
struct Rail {
    x: i32,
    y: i32,
    z: i32,
    straight_only: bool,
    connections: Vec<BlockPos>,
}

impl Rail {
    /// Reads the rail at `(x, y, z)`. Its kind tells whether it may curve; a straight rail's power bit is not part of
    /// its direction.
    fn new(level: &Level, x: i32, y: i32, z: i32) -> Rail {
        let tile = level.get_tile(x, y, z);
        let mut direction = level.get_data(x, y, z);
        // Java cast the block to `RailTile`; only the plain rail curves.
        let straight_only = tile != ids::RAIL;
        if straight_only {
            direction &= -9;
        }
        let mut rail = Rail { x, y, z, straight_only, connections: Vec::with_capacity(4) };
        rail.update_connections(direction);
        rail
    }

    /// `updateConnections`: the two places the direction leads to.
    fn update_connections(&mut self, direction: i32) {
        let (x, y, z) = (self.x, self.y, self.z);
        self.connections.clear();
        let pair = match direction {
            0 => [(x, y, z - 1), (x, y, z + 1)],
            1 => [(x - 1, y, z), (x + 1, y, z)],
            2 => [(x - 1, y, z), (x + 1, y + 1, z)],
            3 => [(x - 1, y + 1, z), (x + 1, y, z)],
            4 => [(x, y + 1, z - 1), (x, y, z + 1)],
            5 => [(x, y, z - 1), (x, y + 1, z + 1)],
            6 => [(x + 1, y, z), (x, y, z + 1)],
            7 => [(x - 1, y, z), (x, y, z + 1)],
            8 => [(x - 1, y, z), (x, y, z - 1)],
            9 => [(x + 1, y, z), (x, y, z - 1)],
            _ => return,
        };
        for (px, py, pz) in pair {
            self.connections.push(BlockPos::new(px, py, pz));
        }
    }

    /// `removeSoftConnections`: keeps the connections to rails that connect back, at their real places.
    fn remove_soft_connections(&mut self, level: &Level) {
        let mut i = 0;
        while i < self.connections.len() {
            match self.get_rail(level, self.connections[i]) {
                Some(rail) if rail.connects_to(self) => {
                    self.connections[i] = BlockPos::new(rail.x, rail.y, rail.z);
                    i += 1;
                }
                _ => {
                    self.connections.remove(i);
                }
            }
        }
    }

    /// `hasRail`: a rail at the place, or one up or down.
    fn has_rail(&self, level: &Level, x: i32, y: i32, z: i32) -> bool {
        is_rail_tile(level, x, y, z) || is_rail_tile(level, x, y + 1, z) || is_rail_tile(level, x, y - 1, z)
    }

    /// `getRail`: the rail at the place, or one up, or one down.
    fn get_rail(&self, level: &Level, p: BlockPos) -> Option<Rail> {
        if is_rail_tile(level, p.x, p.y, p.z) {
            Some(Rail::new(level, p.x, p.y, p.z))
        } else if is_rail_tile(level, p.x, p.y + 1, p.z) {
            Some(Rail::new(level, p.x, p.y + 1, p.z))
        } else if is_rail_tile(level, p.x, p.y - 1, p.z) {
            Some(Rail::new(level, p.x, p.y - 1, p.z))
        } else {
            None
        }
    }

    /// `connectsTo`: a connection to the rail's column (heights not compared).
    fn connects_to(&self, rail: &Rail) -> bool {
        self.connections.iter().any(|p| p.x == rail.x && p.z == rail.z)
    }

    /// `hasConnection`: a connection to the column `(x, z)`.
    fn has_connection(&self, x: i32, _y: i32, z: i32) -> bool {
        self.connections.iter().any(|p| p.x == x && p.z == z)
    }

    /// `countPotentialConnections`: the rails beside it on its four sides, at any of three heights.
    fn count_potential_connections(&self, level: &Level) -> i32 {
        let (x, y, z) = (self.x, self.y, self.z);
        [(x, y, z - 1), (x, y, z + 1), (x - 1, y, z), (x + 1, y, z)]
            .into_iter()
            .filter(|&(x, y, z)| self.has_rail(level, x, y, z))
            .count() as i32
    }

    /// `canConnectTo`: already connected, or a free end. b1.7.3's last test answers yes either way.
    fn can_connect_to(&self, rail: &Rail) -> bool {
        if self.connects_to(rail) {
            return true;
        }
        if self.connections.len() == 2 {
            return false;
        }
        true
    }

    /// `connectTo`: adds the rail and turns to meet it, sloping up to a rail one higher.
    fn connect_to(&mut self, level: &mut Level, rail: &Rail) {
        self.connections.push(BlockPos::new(rail.x, rail.y, rail.z));
        let (x, y, z) = (self.x, self.y, self.z);
        let n = self.has_connection(x, y, z - 1);
        let s = self.has_connection(x, y, z + 1);
        let w = self.has_connection(x - 1, y, z);
        let e = self.has_connection(x + 1, y, z);
        let mut dir = -1;
        if n || s {
            dir = 0;
        }
        if w || e {
            dir = 1;
        }
        if !self.straight_only {
            if s && e && !n && !w {
                dir = 6;
            }
            if s && w && !n && !e {
                dir = 7;
            }
            if n && w && !s && !e {
                dir = 8;
            }
            if n && e && !s && !w {
                dir = 9;
            }
        }
        dir = slope(level, x, y, z, dir);
        if dir < 0 {
            dir = 0;
        }
        let mut data = dir;
        if self.straight_only {
            data = level.get_data(x, y, z) & 8 | dir;
        }
        level.set_data(x, y, z, data);
    }

    /// `hasNeighborRail`: a rail at the place (or a step up or down) that has a free end for this one.
    fn has_neighbor_rail(&self, level: &Level, x: i32, y: i32, z: i32) -> bool {
        let Some(mut rail) = self.get_rail(level, BlockPos::new(x, y, z)) else { return false };
        rail.remove_soft_connections(level);
        rail.can_connect_to(self)
    }

    /// `place`: picks the direction toward the rails around it, a curve preferring south-east when powered and
    /// north-west when not, and slopes up to a rail one higher. If that is new (or `first`), the rails it now points
    /// at turn to meet it.
    fn place(&mut self, level: &mut Level, has_signal: bool, first: bool) {
        let (x, y, z) = (self.x, self.y, self.z);
        let n = self.has_neighbor_rail(level, x, y, z - 1);
        let s = self.has_neighbor_rail(level, x, y, z + 1);
        let w = self.has_neighbor_rail(level, x - 1, y, z);
        let e = self.has_neighbor_rail(level, x + 1, y, z);
        let mut dir = -1;
        if (n || s) && !w && !e {
            dir = 0;
        }
        if (w || e) && !n && !s {
            dir = 1;
        }
        if !self.straight_only {
            if s && e && !n && !w {
                dir = 6;
            }
            if s && w && !n && !e {
                dir = 7;
            }
            if n && w && !s && !e {
                dir = 8;
            }
            if n && e && !s && !w {
                dir = 9;
            }
        }
        if dir == -1 {
            if n || s {
                dir = 0;
            }
            if w || e {
                dir = 1;
            }
            if !self.straight_only {
                if has_signal {
                    if s && e {
                        dir = 6;
                    }
                    if w && s {
                        dir = 7;
                    }
                    if e && n {
                        dir = 9;
                    }
                    if n && w {
                        dir = 8;
                    }
                } else {
                    if n && w {
                        dir = 8;
                    }
                    if e && n {
                        dir = 9;
                    }
                    if w && s {
                        dir = 7;
                    }
                    if s && e {
                        dir = 6;
                    }
                }
            }
        }
        dir = slope(level, x, y, z, dir);
        if dir < 0 {
            dir = 0;
        }
        self.update_connections(dir);
        let mut data = dir;
        if self.straight_only {
            data = level.get_data(x, y, z) & 8 | dir;
        }
        if first || level.get_data(x, y, z) != data {
            level.set_data(x, y, z, data);
            for i in 0..self.connections.len() {
                if let Some(mut rail) = self.get_rail(level, self.connections[i]) {
                    rail.remove_soft_connections(level);
                    if rail.can_connect_to(self) {
                        rail.connect_to(level, self);
                    }
                }
            }
        }
    }
}

/// The slope check of `connectTo` and `place`: a straight rail climbs toward a rail one block up at either end.
fn slope(level: &Level, x: i32, y: i32, z: i32, dir: i32) -> i32 {
    let mut dir = dir;
    if dir == 0 {
        if is_rail_tile(level, x, y + 1, z - 1) {
            dir = 4;
        }
        if is_rail_tile(level, x, y + 1, z + 1) {
            dir = 5;
        }
    }
    if dir == 1 {
        if is_rail_tile(level, x + 1, y + 1, z) {
            dir = 2;
        }
        if is_rail_tile(level, x - 1, y + 1, z) {
            dir = 3;
        }
    }
    dir
}

impl Block for RailBlock {
    block_props!();
    rail_shape_methods!();
    rail_methods!();

    fn get_texture_data(&self, _face: i32, data: i32) -> Icon {
        rail_get_texture_data(&self.props, self.straight_only, data)
    }
}
