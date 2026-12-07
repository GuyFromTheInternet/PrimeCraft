//! `world.item.BedItem`: places a bed, its foot on the block used and its head the way the player faces.

use super::{Item, ItemProps, ItemStack, item_props};
use crate::entity::Entity;
use crate::ids::block as tile;
use crate::level::{Level, LevelSource};
use pc_core::mth;

pub struct BedItem {
    props: ItemProps,
}

impl BedItem {
    pub fn new(n: i32) -> Self {
        BedItem { props: ItemProps::new(n) }
    }
}

impl Item for BedItem {
    item_props!();

    /// `useOn`: on a block's top only. The foot goes above it and the head one block the way the player faces, both
    /// in empty places over solid blocks. The foot's data is the direction, the head's the direction and 8.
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
        let dir = mth::floor_f64((player.base().y_rot * 4.0 / 360.0) as f64 + 0.5) & 3;
        let (xra, zra) = match dir {
            0 => (0, 1),
            1 => (-1, 0),
            2 => (0, -1),
            _ => (1, 0),
        };
        if level.is_empty_tile(x, y, z)
            && level.is_empty_tile(x + xra, y, z + zra)
            && level.is_solid_tile(x, y - 1, z)
            && level.is_solid_tile(x + xra, y - 1, z + zra)
        {
            level.set_tile_and_data(x, y, z, tile::BED, dir);
            level.set_tile_and_data(x + xra, y, z + zra, tile::BED, dir + 8);
            stack.count -= 1;
            true
        } else {
            false
        }
    }
}
