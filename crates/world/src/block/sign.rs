//! `world.level.tile.SignTile`: the sign, on a post (63) or on a wall (68, facing data 2-5). It drops as a sign item
//! when what holds it goes.

use super::entity::{entity_tile_methods, entity_tile_props};
use super::{Block, BlockProps, FULL_CUBE, shape};
use crate::ids::item;
use crate::level::{Level, LevelSource};
use crate::material;
use pc_core::{Aabb, JavaRandom};

pub struct SignBlock {
    props: BlockProps,
    on_ground: bool,
}

impl SignBlock {
    /// Java also took the block entity's class (always `SignTileEntity`); WP05's `new_tile_entity` makes one.
    pub fn new(id: i32, on_ground: bool) -> Self {
        let r = 0.25f32;
        let h = 1.0f32;
        SignBlock {
            props: entity_tile_props(id, &material::WOOD, false).set_shape(0.5 - r, 0.0, 0.5 - r, 0.5 + r, h, 0.5 + r),
            on_ground,
        }
    }

    pub fn is_on_ground(&self) -> bool {
        self.on_ground
    }
}

impl Block for SignBlock {
    block_props!();
    entity_tile_methods!("Sign");

    fn get_aabb(&self, _level: &dyn LevelSource, _x: i32, _y: i32, _z: i32) -> Option<Aabb> {
        None
    }

    /// A wall sign by its data, the full cube for other data. A sign on a post keeps its constructor's shape.
    fn get_shape(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Aabb {
        if self.on_ground {
            return self.props.shape;
        }
        let face = level.get_data(x, y, z);
        let h0 = 0.28125f32;
        let h1 = 0.78125f32;
        let w0 = 0.0f32;
        let w1 = 1.0f32;
        let d0 = 0.125f32;
        match face {
            2 => shape(w0, h0, 1.0 - d0, w1, h1, 1.0),
            3 => shape(w0, h0, 0.0, w1, h1, d0),
            4 => shape(1.0 - d0, h0, w0, 1.0, h1, w1),
            5 => shape(0.0, h0, w0, d0, h1, w1),
            _ => FULL_CUBE,
        }
    }

    fn get_render_shape(&self) -> i32 {
        -1
    }

    fn get_resource(&self, _data: i32, _random: &mut JavaRandom) -> i32 {
        item::SIGN
    }

    /// Drops the sign when the block under a standing sign, or behind a wall sign, is no longer solid.
    fn neighbor_changed(&self, level: &mut Level, x: i32, y: i32, z: i32, _type: i32) {
        let remove = if self.on_ground {
            !level.get_material(x, y - 1, z).is_solid()
        } else {
            let face = level.get_data(x, y, z);
            let mut remove = true;
            if face == 2 && level.get_material(x, y, z + 1).is_solid() {
                remove = false;
            }
            if face == 3 && level.get_material(x, y, z - 1).is_solid() {
                remove = false;
            }
            if face == 4 && level.get_material(x + 1, y, z).is_solid() {
                remove = false;
            }
            if face == 5 && level.get_material(x - 1, y, z).is_solid() {
                remove = false;
            }
            remove
        };
        if remove {
            let data = level.get_data(x, y, z);
            self.spawn_resources(level, x, y, z, data);
            level.set_tile(x, y, z, 0);
        }
    }

    fn is_cube_shaped(&self) -> bool {
        false
    }

    fn is_solid_render(&self) -> bool {
        false
    }
}
