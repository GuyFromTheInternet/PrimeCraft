//! `world.item.SeedItem`: seeds, which plant a block (wheat) on farmland. Planting is WP06's.

use super::{Item, ItemProps, item_props};

pub struct SeedItem {
    props: ItemProps,
    pub result_id: i32,
}

impl SeedItem {
    pub fn new(n: i32, result_id: i32) -> Self {
        SeedItem { props: ItemProps::new(n), result_id }
    }
}

impl Item for SeedItem {
    item_props!();
}
