//! `world.item.TreeTileItem`: logs by type (aux 0-2), placed with their aux value as data.

use super::block::block_item_methods;
use super::item::block;
use super::{Item, ItemProps, item_props};
use crate::block::Icon;

pub struct TreeBlockItem {
    props: ItemProps,
    tile_id: i32,
}

impl TreeBlockItem {
    /// Stacked by data, no damage.
    pub fn new(n: i32) -> Self {
        TreeBlockItem { props: ItemProps::new(n).set_max_damage(0).set_stacked_by_data(true), tile_id: n + 256 }
    }
}

impl Item for TreeBlockItem {
    item_props!();
    block_item_methods!();

    fn get_icon(&self, aux_value: i32) -> Icon {
        block(crate::ids::block::TREE_TRUNK).get_texture_data(2, aux_value)
    }

    fn get_level_data_for_aux_value(&self, aux_value: i32) -> i32 {
        aux_value
    }
}
