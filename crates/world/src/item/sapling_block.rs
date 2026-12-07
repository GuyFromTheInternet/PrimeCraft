//! `world.item.SaplingTileItem`: saplings by type (aux 0-2), placed with their aux value as data.

use super::block::block_item_methods;
use super::item::block;
use super::{Item, ItemProps, item_props};
use crate::block::Icon;

pub struct SaplingBlockItem {
    props: ItemProps,
    tile_id: i32,
}

impl SaplingBlockItem {
    /// Stacked by data, no damage.
    pub fn new(n: i32) -> Self {
        SaplingBlockItem { props: ItemProps::new(n).set_max_damage(0).set_stacked_by_data(true), tile_id: n + 256 }
    }
}

impl Item for SaplingBlockItem {
    item_props!();
    block_item_methods!();

    fn get_icon(&self, aux_value: i32) -> Icon {
        block(crate::ids::block::SAPLING).get_texture_data(0, aux_value)
    }

    fn get_level_data_for_aux_value(&self, aux_value: i32) -> i32 {
        aux_value
    }
}
