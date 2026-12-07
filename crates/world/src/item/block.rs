//! `world.item.TileItem`: the item of a block. Every block without an item class of its own gets one, with the
//! block's id. It is drawn with the block's side texture and named after the block. Placing it is WP06's.

use super::item::block;
use super::{Item, ItemProps, ItemStack, item_props};
use crate::block::Icon;

pub struct BlockItem {
    props: ItemProps,
    tile_id: i32,
}

impl BlockItem {
    /// `new TileItem(id - 256)`: `n` is the block id less 256, so the item's id is the block's.
    pub fn new(n: i32) -> Self {
        BlockItem { props: ItemProps::new(n), tile_id: n + 256 }
    }

    pub fn get_tile_id(&self) -> i32 {
        self.tile_id
    }
}

/// `TileItem.getDescriptionId()`: the block's, whatever the item's own field says.
pub fn block_item_get_description_id(tile_id: i32) -> Option<String> {
    block(tile_id).get_description_id().map(str::to_owned)
}

impl Item for BlockItem {
    item_props!();

    fn get_icon(&self, aux_value: i32) -> Icon {
        let _ = aux_value;
        block(self.tile_id).get_texture(2)
    }

    fn has_block_icon(&self) -> bool {
        true
    }

    fn get_description_id(&self) -> Option<String> {
        block_item_get_description_id(self.tile_id)
    }

    fn get_description_id_for(&self, stack: &ItemStack) -> Option<String> {
        let _ = stack;
        block_item_get_description_id(self.tile_id)
    }
}

/// Implements the `TileItem` methods a subclass inherits unchanged: `hasBlockIcon` and both `getDescriptionId`s.
/// With `own_description_for`, it leaves out `getDescriptionId(ItemInstance)` for a class that overrides it. The struct
/// needs a `tile_id` field.
macro_rules! block_item_methods {
    () => {
        $crate::item::block::block_item_methods!(own_description_for);

        fn get_description_id_for(&self, stack: &$crate::item::ItemStack) -> Option<String> {
            let _ = stack;
            $crate::item::block::block_item_get_description_id(self.tile_id)
        }
    };
    (own_description_for) => {
        fn has_block_icon(&self) -> bool {
            true
        }

        fn get_description_id(&self) -> Option<String> {
            $crate::item::block::block_item_get_description_id(self.tile_id)
        }
    };
}
pub(crate) use block_item_methods;
