//! `world.item.DataItem`: the base of items whose aux value names saved data (the map). It adds nothing to `Item`,
//! so here it is only its constructor.

use super::ItemProps;

/// The `DataItem` constructor's properties: `Item`'s.
pub fn data_item_props(n: i32) -> ItemProps {
    ItemProps::new(n)
}
