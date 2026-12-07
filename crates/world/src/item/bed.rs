//! `world.item.BedItem`: places a bed. Placing it is WP06's.

use super::{Item, ItemProps, item_props};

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
}
