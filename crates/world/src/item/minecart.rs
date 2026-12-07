//! `world.item.MinecartItem`: places a minecart of a type (0 plain, 1 chest, 2 furnace) on a rail. Placing it is
//! WP06's.

use super::{Item, ItemProps, item_props};

pub struct MinecartItem {
    props: ItemProps,
    pub type_: i32,
}

impl MinecartItem {
    /// Stacks of one.
    pub fn new(n: i32, type_: i32) -> Self {
        MinecartItem { props: ItemProps::new(n).set_max_stack_size(1), type_ }
    }
}

impl Item for MinecartItem {
    item_props!();
}
