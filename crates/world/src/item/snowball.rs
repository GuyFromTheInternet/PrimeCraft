//! `world.item.SnowballItem`: the snowball, thrown. Throwing it is WP06's.

use super::{Item, ItemProps, item_props};

pub struct SnowballItem {
    props: ItemProps,
}

impl SnowballItem {
    /// Stacks of sixteen.
    pub fn new(n: i32) -> Self {
        SnowballItem { props: ItemProps::new(n).set_max_stack_size(16) }
    }
}

impl Item for SnowballItem {
    item_props!();
}
