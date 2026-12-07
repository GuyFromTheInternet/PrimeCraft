//! `world.item.PistonItem`: the piston's items. They place with data 7, which the piston turns to face the player.

use super::block::block_item_methods;
use super::item::block;
use super::{Item, ItemProps, item_props};
use crate::block::Icon;

pub struct PistonItem {
    props: ItemProps,
    tile_id: i32,
}

impl PistonItem {
    pub fn new(n: i32) -> Self {
        PistonItem { props: ItemProps::new(n), tile_id: n + 256 }
    }
}

impl Item for PistonItem {
    item_props!();
    block_item_methods!();

    /// `TileItem`'s.
    fn get_icon(&self, aux_value: i32) -> Icon {
        let _ = aux_value;
        block(self.tile_id).get_texture(2)
    }

    fn get_level_data_for_aux_value(&self, aux_value: i32) -> i32 {
        let _ = aux_value;
        7
    }
}
