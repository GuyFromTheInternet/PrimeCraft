//! `world.item.BowItem`: the bow. Shooting is WP06's.

use super::{Item, ItemProps, item_props};

pub struct BowItem {
    props: ItemProps,
}

impl BowItem {
    /// Stacks of one.
    pub fn new(n: i32) -> Self {
        BowItem { props: ItemProps::new(n).set_max_stack_size(1) }
    }
}

impl Item for BowItem {
    item_props!();
}
