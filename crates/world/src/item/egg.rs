//! `world.item.EggItem`: the egg, thrown. Throwing it is WP06's.

use super::{Item, ItemProps, item_props};

pub struct EggItem {
    props: ItemProps,
}

impl EggItem {
    /// Stacks of sixteen.
    pub fn new(n: i32) -> Self {
        EggItem { props: ItemProps::new(n).set_max_stack_size(16) }
    }
}

impl Item for EggItem {
    item_props!();
}
