//! `world.item.DoorItem`: places a wooden or iron door, by its material, its hinge on the side with a door or more
//! solid blocks.

use super::item::block;
use super::{Item, ItemProps, ItemStack, item_props};
use crate::entity::Entity;
use crate::ids::block as tile;
use crate::level::{Level, LevelSource};
use crate::material::{self, Material};
use pc_core::mth;

pub struct DoorItem {
    props: ItemProps,
    pub material: &'static Material,
}

impl DoorItem {
    /// Stacks of one.
    pub fn new(n: i32, material: &'static Material) -> Self {
        DoorItem { props: ItemProps::new(n).set_max_stack_size(1), material }
    }
}

impl Item for DoorItem {
    item_props!();

    /// `useOn`: on a block's top only. The lower half goes above it, facing away from the player, and the upper half
    /// above that (data and 8). The door turns to hinge on its left when a door is to its left and not to its right, or
    /// when its right has more solid blocks than its left. Both halves are set before the neighbours hear of either.
    fn use_on(
        &self,
        stack: &mut ItemStack,
        player: &mut dyn Entity,
        level: &mut Level,
        x: i32,
        y: i32,
        z: i32,
        face: i32,
    ) -> bool {
        if face != 1 {
            return false;
        }
        let y = y + 1;
        let tile = if *self.material == material::WOOD { tile::DOOR_WOOD } else { tile::DOOR_IRON };
        if !block(tile).may_place(level, x, y, z) {
            return false;
        }
        let mut dir = mth::floor_f64(((player.base().y_rot + 180.0) * 4.0 / 360.0) as f64 - 0.5) & 3;
        let (xra, zra) = match dir {
            0 => (0, 1),
            1 => (-1, 0),
            2 => (0, -1),
            _ => (1, 0),
        };
        let solid_left =
            level.is_solid_tile(x - xra, y, z - zra) as i32 + level.is_solid_tile(x - xra, y + 1, z - zra) as i32;
        let solid_right =
            level.is_solid_tile(x + xra, y, z + zra) as i32 + level.is_solid_tile(x + xra, y + 1, z + zra) as i32;
        let door_left = level.get_tile(x - xra, y, z - zra) == tile || level.get_tile(x - xra, y + 1, z - zra) == tile;
        let door_right = level.get_tile(x + xra, y, z + zra) == tile || level.get_tile(x + xra, y + 1, z + zra) == tile;
        let flip = door_left && !door_right || solid_right > solid_left;
        if flip {
            dir = (dir - 1) & 3;
            dir += 4;
        }
        level.no_neighbor_update = true;
        level.set_tile_and_data(x, y, z, tile, dir);
        level.set_tile_and_data(x, y + 1, z, tile, dir + 8);
        level.no_neighbor_update = false;
        level.update_neighbors_at(x, y, z, tile);
        level.update_neighbors_at(x, y + 1, z, tile);
        stack.count -= 1;
        true
    }
}
