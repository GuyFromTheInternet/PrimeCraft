//! `world.item.FlintAndSteelItem`: lights fires, 64 times. Lighting is WP06's.

use super::{Item, ItemProps, item_props};

pub struct FlintAndSteelItem {
    props: ItemProps,
}

impl FlintAndSteelItem {
    /// Stacks of one, 64 uses.
    pub fn new(n: i32) -> Self {
        FlintAndSteelItem { props: ItemProps::new(n).set_max_stack_size(1).set_max_damage(64) }
    }
}

impl Item for FlintAndSteelItem {
    item_props!();
}
