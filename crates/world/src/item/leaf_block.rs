//! `world.item.LeafTileItem`: leaves by type (aux 0-2), placed with the "player placed" bit (8) so they never decay,
//! and drawn with the type's foliage colour.

use super::block::block_item_methods;
use super::item::block;
use super::{Item, ItemProps, item_props};
use crate::block::Icon;
use crate::block::leaf::{FOLIAGE_BIRCH, FOLIAGE_DEFAULT, FOLIAGE_EVERGREEN};

pub struct LeafBlockItem {
    props: ItemProps,
    tile_id: i32,
}

impl LeafBlockItem {
    /// Stacked by data, no damage.
    pub fn new(n: i32) -> Self {
        LeafBlockItem { props: ItemProps::new(n).set_max_damage(0).set_stacked_by_data(true), tile_id: n + 256 }
    }
}

impl Item for LeafBlockItem {
    item_props!();
    block_item_methods!();

    fn get_level_data_for_aux_value(&self, aux_value: i32) -> i32 {
        aux_value | 8
    }

    fn get_icon(&self, aux_value: i32) -> Icon {
        block(crate::ids::block::LEAVES).get_texture_data(0, aux_value)
    }

    fn get_color(&self, data: i32) -> i32 {
        if (data & 1) == 1 {
            FOLIAGE_EVERGREEN
        } else if (data & 2) == 2 {
            FOLIAGE_BIRCH
        } else {
            FOLIAGE_DEFAULT
        }
    }
}
