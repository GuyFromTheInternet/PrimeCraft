//! `world.level.tile.TorchTile`: the torch, on the floor or a fence (data 5) or on a wall (data 1-4), which drops when
//! what holds it goes. Redstone torches share its placing and survival.
//!
//! Java set the torch's shape inside `clip` only; here [`Block::get_shape`] gives that shape, so the selection box
//! (which Java read from whatever `clip` had left) agrees with it.

use super::{Block, BlockProps, shape};
use crate::ids::block as tile;
use crate::level::{Level, LevelSource};
use crate::material;
use pc_core::{Aabb, JavaRandom};

pub struct TorchBlock {
    props: BlockProps,
}

impl TorchBlock {
    pub fn new(id: i32) -> Self {
        TorchBlock { props: torch_props(id) }
    }
}

/// The `TorchTile` constructor.
pub fn torch_props(id: i32) -> BlockProps {
    BlockProps::new(id, &material::DECORATION, false).set_ticking(true)
}

/// The shape `TorchTile.clip` sets for its data.
pub fn torch_shape(data: i32) -> Aabb {
    let dir = data & 7;
    let mut r = 0.15f32;
    if dir == 1 {
        shape(0.0, 0.2, 0.5 - r, r * 2.0, 0.8, 0.5 + r)
    } else if dir == 2 {
        shape(1.0 - r * 2.0, 0.2, 0.5 - r, 1.0, 0.8, 0.5 + r)
    } else if dir == 3 {
        shape(0.5 - r, 0.2, 0.0, 0.5 + r, 0.8, r * 2.0)
    } else if dir == 4 {
        shape(0.5 - r, 0.2, 1.0 - r * 2.0, 0.5 + r, 0.8, 1.0)
    } else {
        r = 0.1;
        shape(0.5 - r, 0.0, 0.5 - r, 0.5 + r, 0.6, 0.5 + r)
    }
}

/// Implements `TorchTile`'s overrides of the shape methods, for it and the redstone torch.
macro_rules! torch_shape_methods {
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

        fn is_cube_shaped(&self) -> bool {
            false
        }

        fn get_render_shape(&self) -> i32 {
            2
        }

        fn get_shape(&self, level: &dyn $crate::level::LevelSource, x: i32, y: i32, z: i32) -> pc_core::Aabb {
            $crate::block::torch::torch_shape(level.get_data(x, y, z))
        }
    };
}
pub(crate) use torch_shape_methods;

/// `isConnection`: what a torch stands on: a solid block or a fence.
fn is_connection(level: &Level, x: i32, y: i32, z: i32) -> bool {
    level.is_solid_tile(x, y, z) || level.get_tile(x, y, z) == tile::FENCE
}

/// `TorchTile.mayPlace`: beside a solid block or on a connection.
pub fn torch_may_place(level: &Level, x: i32, y: i32, z: i32) -> bool {
    level.is_solid_tile(x - 1, y, z)
        || level.is_solid_tile(x + 1, y, z)
        || level.is_solid_tile(x, y, z - 1)
        || level.is_solid_tile(x, y, z + 1)
        || is_connection(level, x, y - 1, z)
}

/// `TorchTile.setPlacedOnFace`: on the face it was placed against, if that holds it.
pub fn torch_set_placed_on_face(level: &mut Level, x: i32, y: i32, z: i32, face: i32) {
    let mut dir = level.get_data(x, y, z);
    if face == 1 && is_connection(level, x, y - 1, z) {
        dir = 5;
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
    level.set_data(x, y, z, dir);
}

/// `TorchTile.onPlace`: picks the first wall that holds it (west, east, north, south, then the floor), then drops if
/// none does.
pub fn torch_on_place<B: Block + ?Sized>(b: &B, level: &mut Level, x: i32, y: i32, z: i32) {
    if level.is_solid_tile(x - 1, y, z) {
        level.set_data(x, y, z, 1);
    } else if level.is_solid_tile(x + 1, y, z) {
        level.set_data(x, y, z, 2);
    } else if level.is_solid_tile(x, y, z - 1) {
        level.set_data(x, y, z, 3);
    } else if level.is_solid_tile(x, y, z + 1) {
        level.set_data(x, y, z, 4);
    } else if is_connection(level, x, y - 1, z) {
        level.set_data(x, y, z, 5);
    }
    torch_check_can_survive(b, level, x, y, z);
}

/// `TorchTile.neighborChanged`: drops when the block it hangs on is gone.
pub fn torch_neighbor_changed<B: Block + ?Sized>(b: &B, level: &mut Level, x: i32, y: i32, z: i32) {
    if torch_check_can_survive(b, level, x, y, z) {
        let dir = level.get_data(x, y, z);
        let mut replace = false;
        if !level.is_solid_tile(x - 1, y, z) && dir == 1 {
            replace = true;
        }
        if !level.is_solid_tile(x + 1, y, z) && dir == 2 {
            replace = true;
        }
        if !level.is_solid_tile(x, y, z - 1) && dir == 3 {
            replace = true;
        }
        if !level.is_solid_tile(x, y, z + 1) && dir == 4 {
            replace = true;
        }
        if !is_connection(level, x, y - 1, z) && dir == 5 {
            replace = true;
        }
        if replace {
            let data = level.get_data(x, y, z);
            b.spawn_resources(level, x, y, z, data);
            level.set_tile(x, y, z, 0);
        }
    }
}

/// `TorchTile.checkCanSurvive`: drops when nothing holds it, returning whether it stays.
pub fn torch_check_can_survive<B: Block + ?Sized>(b: &B, level: &mut Level, x: i32, y: i32, z: i32) -> bool {
    if !b.may_place(level, x, y, z) {
        let data = level.get_data(x, y, z);
        b.spawn_resources(level, x, y, z, data);
        level.set_tile(x, y, z, 0);
        false
    } else {
        true
    }
}

impl Block for TorchBlock {
    block_props!();
    torch_shape_methods!();

    fn may_place(&self, level: &Level, x: i32, y: i32, z: i32) -> bool {
        torch_may_place(level, x, y, z)
    }

    fn set_placed_on_face(&self, level: &mut Level, x: i32, y: i32, z: i32, face: i32) {
        torch_set_placed_on_face(level, x, y, z, face);
    }

    /// A torch without a direction (data 0) finds one.
    fn tick(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        if level.get_data(x, y, z) == 0 {
            self.on_place(level, x, y, z);
        }
    }

    fn on_place(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        torch_on_place(self, level, x, y, z);
    }

    fn neighbor_changed(&self, level: &mut Level, x: i32, y: i32, z: i32, _type: i32) {
        torch_neighbor_changed(self, level, x, y, z);
    }

    /// Smoke and a flame at the tip. Java added the float offsets to the int position in float arithmetic.
    fn animate_tick(&self, level: &mut Level, xt: i32, yt: i32, zt: i32, _random: &mut JavaRandom) {
        let dir = level.get_data(xt, yt, zt);
        let x = (xt as f32 + 0.5f32) as f64;
        let y = (yt as f32 + 0.7f32) as f64;
        let z = (zt as f32 + 0.5f32) as f64;
        let h = 0.22f32 as f64;
        let r = 0.27f32 as f64;
        let (px, py, pz) = match dir {
            1 => (x - r, y + h, z),
            2 => (x + r, y + h, z),
            3 => (x, y + h, z - r),
            4 => (x, y + h, z + r),
            _ => (x, y, z),
        };
        level.add_particle("smoke", px, py, pz, 0.0, 0.0, 0.0);
        level.add_particle("flame", px, py, pz, 0.0, 0.0, 0.0);
    }
}
