//! `world.item.HoeItem`: tills grass and dirt into farmland, wearing by its tier's uses. Tilling is WP06's.

use super::{Item, ItemProps, Tier, item_props};

pub struct HoeItem {
    props: ItemProps,
}

impl HoeItem {
    /// Stacks of one, with the tier's uses.
    pub fn new(n: i32, tier: Tier) -> Self {
        HoeItem { props: ItemProps::new(n).set_max_stack_size(1).set_max_damage(tier.get_uses()) }
    }
}

impl Item for HoeItem {
    item_props!();

    fn is_hand_equipped(&self) -> bool {
        true
    }
}
