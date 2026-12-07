//! `world.item.SaddleItem`: the saddle. Saddling a pig is WP06's.

use super::{Item, ItemProps, item_props};

pub struct SaddleItem {
    props: ItemProps,
}

impl SaddleItem {
    /// Stacks of one.
    pub fn new(n: i32) -> Self {
        SaddleItem { props: ItemProps::new(n).set_max_stack_size(1) }
    }
}

impl Item for SaddleItem {
    item_props!();
}
