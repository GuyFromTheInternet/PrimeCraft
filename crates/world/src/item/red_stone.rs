//! `world.item.RedStoneItem`: redstone dust. Placing it is WP06's.

use super::{Item, ItemProps, item_props};

pub struct RedStoneItem {
    props: ItemProps,
}

impl RedStoneItem {
    pub fn new(n: i32) -> Self {
        RedStoneItem { props: ItemProps::new(n) }
    }
}

impl Item for RedStoneItem {
    item_props!();
}
