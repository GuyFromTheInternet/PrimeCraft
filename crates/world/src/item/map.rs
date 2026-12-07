//! `world.item.MapItem`: the map, whose aux value is its saved data's number. Drawing and its saved data are WP06's.

use super::data::data_item_props;
use super::{Item, ItemProps, item_props};

pub struct MapItem {
    props: ItemProps,
}

impl MapItem {
    /// Stacks of one.
    pub fn new(n: i32) -> Self {
        MapItem { props: data_item_props(n).set_max_stack_size(1) }
    }
}

impl Item for MapItem {
    item_props!();
}
