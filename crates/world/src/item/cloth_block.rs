//! `world.item.ClothTileItem`: wool, whose aux value is the colour with its bits flipped (`!aux & 15` is the block
//! data). It places as any block item does.

use super::block::block_item_methods;
use super::dye_powder::COLOR_DESCS;
use super::item::block;
use super::{Item, ItemProps, ItemStack, item_props};
use crate::block::Icon;
use crate::block::cloth::ClothBlock;

pub struct ClothBlockItem {
    props: ItemProps,
    tile_id: i32,
}

impl ClothBlockItem {
    /// Stacked by data, no damage.
    pub fn new(n: i32) -> Self {
        ClothBlockItem { props: ItemProps::new(n).set_max_damage(0).set_stacked_by_data(true), tile_id: n + 256 }
    }
}

impl Item for ClothBlockItem {
    item_props!();
    block_item_methods!(own_description_for);

    fn get_icon(&self, aux_value: i32) -> Icon {
        block(crate::ids::block::CLOTH).get_texture_data(2, ClothBlock::get_tile_data_for_item_aux_value(aux_value))
    }

    fn get_level_data_for_aux_value(&self, aux_value: i32) -> i32 {
        aux_value
    }

    fn get_description_id_for(&self, stack: &ItemStack) -> Option<String> {
        let base = self.get_description_id();
        let colour = COLOR_DESCS[ClothBlock::get_tile_data_for_item_aux_value(stack.get_aux_value()) as usize];
        Some(format!("{}.{colour}", base.as_deref().unwrap_or("null")))
    }
}
