//! `world.item.BucketItem`: the empty bucket (content 0), water and lava buckets (the flowing liquid's block id) and
//! the milk bucket (-1). Filling and emptying are WP06's.

use super::{Item, ItemProps, item_props};

pub struct BucketItem {
    props: ItemProps,
    /// The block it pours: 0 for empty, -1 for milk.
    pub content: i32,
}

impl BucketItem {
    /// Stacks of one.
    pub fn new(n: i32, content: i32) -> Self {
        BucketItem { props: ItemProps::new(n).set_max_stack_size(1), content }
    }
}

impl Item for BucketItem {
    item_props!();
}
