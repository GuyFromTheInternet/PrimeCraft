//! `world.item.PaintingItem`: the painting. Hanging it is WP06's.

use super::{Item, ItemProps, item_props};

pub struct PaintingItem {
    props: ItemProps,
}

impl PaintingItem {
    pub fn new(n: i32) -> Self {
        PaintingItem { props: ItemProps::new(n) }
    }
}

impl Item for PaintingItem {
    item_props!();
}
