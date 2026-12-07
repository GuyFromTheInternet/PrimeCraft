//! `world.item.StoneSlabTileItem`: slabs by kind (aux 0-3), placed with their aux value as data.

use super::block::block_item_methods;
use super::item::block;
use super::{Item, ItemProps, ItemStack, item_props};
use crate::block::Icon;
use crate::block::stone_slab::SLAB_NAMES;

pub struct StoneSlabBlockItem {
    props: ItemProps,
    tile_id: i32,
}

impl StoneSlabBlockItem {
    /// Stacked by data, no damage.
    pub fn new(n: i32) -> Self {
        StoneSlabBlockItem { props: ItemProps::new(n).set_max_damage(0).set_stacked_by_data(true), tile_id: n + 256 }
    }
}

impl Item for StoneSlabBlockItem {
    item_props!();
    block_item_methods!(own_description_for);

    fn get_icon(&self, aux_value: i32) -> Icon {
        block(crate::ids::block::STONE_SLAB_HALF).get_texture_data(2, aux_value)
    }

    fn get_level_data_for_aux_value(&self, aux_value: i32) -> i32 {
        aux_value
    }

    /// Java indexed with the whole aux value, and threw past 3; this panics there.
    fn get_description_id_for(&self, stack: &ItemStack) -> Option<String> {
        let base = self.get_description_id();
        Some(format!("{}.{}", base.as_deref().unwrap_or("null"), SLAB_NAMES[stack.get_aux_value() as usize]))
    }
}
