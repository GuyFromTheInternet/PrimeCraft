//! `world.item.SignItem`: the sign. Placing it is WP06's.

use super::{Item, ItemProps, item_props};

pub struct SignItem {
    props: ItemProps,
}

impl SignItem {
    /// Stacks of one.
    pub fn new(n: i32) -> Self {
        SignItem { props: ItemProps::new(n).set_max_stack_size(1) }
    }
}

impl Item for SignItem {
    item_props!();
}
