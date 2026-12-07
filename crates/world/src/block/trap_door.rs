//! `world.level.tile.TrapDoorTile`: the trapdoor, a slab on the floor when shut and against a wall when open. It hangs
//! on the wall it was placed against; hands and redstone open it.

use super::blocks;
use super::{Block, BlockProps, shape, tile_clip};
use crate::entity::Entity;
use crate::level::Level;
use crate::level::LevelSource;
use crate::material;
use crate::material::Material;
use pc_core::{Aabb, HitResult, Vec3};

pub struct TrapDoorBlock {
    props: BlockProps,
}

impl TrapDoorBlock {
    pub fn new(id: i32, material: &'static Material) -> Self {
        let r = 0.5f32;
        let h = 1.0f32;
        TrapDoorBlock {
            props: BlockProps::new(id, material, false).set_shape(0.5 - r, 0.0, 0.5 - r, 0.5 + r, h, 0.5 + r),
        }
    }

    /// `setShape(int data)`, returned.
    pub fn shape_for(data: i32) -> Aabb {
        let r = 0.1875f32;
        let mut s = shape(0.0, 0.0, 0.0, 1.0, r, 1.0);
        if Self::is_open(data) {
            if (data & 3) == 0 {
                s = shape(0.0, 0.0, 1.0 - r, 1.0, 1.0, 1.0);
            }
            if (data & 3) == 1 {
                s = shape(0.0, 0.0, 0.0, 1.0, 1.0, r);
            }
            if (data & 3) == 2 {
                s = shape(1.0 - r, 0.0, 0.0, 1.0, 1.0, 1.0);
            }
            if (data & 3) == 3 {
                s = shape(0.0, 0.0, 0.0, r, 1.0, 1.0);
            }
        }
        s
    }

    pub fn is_open(data: i32) -> bool {
        (data & 4) != 0
    }

    /// `setOpen`.
    pub fn set_open(&self, level: &mut Level, x: i32, y: i32, z: i32, should_open: bool) {
        let dir = level.get_data(x, y, z);
        let was_open = (dir & 4) > 0;
        if was_open != should_open {
            level.set_data(x, y, z, dir ^ 4);
            level.level_event(None, 1003, x, y, z, 0);
        }
    }
}

impl Block for TrapDoorBlock {
    block_props!();

    fn attack(&self, level: &mut Level, x: i32, y: i32, z: i32, player: &mut dyn Entity) {
        self.use_(level, x, y, z, player);
    }

    fn use_(&self, level: &mut Level, x: i32, y: i32, z: i32, player: &mut dyn Entity) -> bool {
        if *self.props.material == material::METAL {
            return true;
        }
        let dir = level.get_data(x, y, z);
        level.set_data(x, y, z, dir ^ 4);
        level.level_event(Some(player.base().id), 1003, x, y, z, 0);
        true
    }

    /// Drops when its wall goes, and follows the power when a signal source beside it changes. b1.7.3 went on to the
    /// power check even after dropping it, and so does this.
    fn neighbor_changed(&self, level: &mut Level, x: i32, y: i32, z: i32, type_: i32) {
        if level.is_online {
            return;
        }
        let data = level.get_data(x, y, z);
        let mut xt = x;
        let mut zt = z;
        if (data & 3) == 0 {
            zt += 1;
        }
        if (data & 3) == 1 {
            zt -= 1;
        }
        if (data & 3) == 2 {
            xt += 1;
        }
        if (data & 3) == 3 {
            xt -= 1;
        }
        if !level.is_solid_tile(xt, y, zt) {
            level.set_tile(x, y, z, 0);
            self.spawn_resources(level, x, y, z, data);
        }
        if type_ > 0 && blocks().get(type_).is_some_and(|b| b.is_signal_source()) {
            let signal = level.has_neighbor_signal(x, y, z);
            self.set_open(level, x, y, z, signal);
        }
    }

    fn set_placed_on_face(&self, level: &mut Level, x: i32, y: i32, z: i32, face: i32) {
        let mut dir = 0;
        if face == 2 {
            dir = 0;
        }
        if face == 3 {
            dir = 1;
        }
        if face == 4 {
            dir = 2;
        }
        if face == 5 {
            dir = 3;
        }
        level.set_data(x, y, z, dir);
    }

    /// Only against the side of a solid block.
    fn may_place_on_face(&self, level: &Level, x: i32, y: i32, z: i32, face: i32) -> bool {
        let (mut x, mut z) = (x, z);
        if face == 0 || face == 1 {
            return false;
        }
        if face == 2 {
            z += 1;
        }
        if face == 3 {
            z -= 1;
        }
        if face == 4 {
            x += 1;
        }
        if face == 5 {
            x -= 1;
        }
        level.is_solid_tile(x, y, z)
    }

    fn is_solid_render(&self) -> bool {
        false
    }

    fn is_cube_shaped(&self) -> bool {
        false
    }

    fn get_render_shape(&self) -> i32 {
        0
    }

    fn get_shape(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Aabb {
        Self::shape_for(level.get_data(x, y, z))
    }

    fn get_default_shape(&self) -> Aabb {
        let r = 0.1875f32;
        shape(0.0, 0.5 - r / 2.0, 0.0, 1.0, 0.5 + r / 2.0, 1.0)
    }

    fn clip(&self, level: &dyn LevelSource, xt: i32, yt: i32, zt: i32, a: Vec3, b: Vec3) -> Option<HitResult> {
        tile_clip(self.get_shape(level, xt, yt, zt), xt, yt, zt, a, b)
    }
}
