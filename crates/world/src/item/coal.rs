//! `world.item.CoalItem`: coal (aux 0) and charcoal (aux 1).

use super::{Item, ItemProps, ItemStack, item_props};

pub struct CoalItem {
    props: ItemProps,
}

impl CoalItem {
    /// Stacked by data, no damage.
    pub fn new(n: i32) -> Self {
        CoalItem { props: ItemProps::new(n).set_stacked_by_data(true).set_max_damage(0) }
    }
}

impl Item for CoalItem {
    item_props!();

    fn get_description_id_for(&self, stack: &ItemStack) -> Option<String> {
        Some(if stack.get_aux_value() == 1 { "item.charcoal" } else { "item.coal" }.to_owned())
    }
}
