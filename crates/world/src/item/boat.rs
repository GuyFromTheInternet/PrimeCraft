//! `world.item.BoatItem`: the boat. Launching it is WP06's.

use super::{Item, ItemProps, item_props};

pub struct BoatItem {
    props: ItemProps,
}

impl BoatItem {
    /// Stacks of one.
    pub fn new(n: i32) -> Self {
        BoatItem { props: ItemProps::new(n).set_max_stack_size(1) }
    }
}

impl Item for BoatItem {
    item_props!();
}
