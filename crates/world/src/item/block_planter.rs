//! `world.item.TilePlanterItem`: an item that places a block of another id (sugar canes, the cake, the repeater).
//! Placing it is WP06's.

use super::{Item, ItemProps, item_props};

pub struct BlockPlanterItem {
    props: ItemProps,
    pub tile_id: i32,
}

impl BlockPlanterItem {
    pub fn new(n: i32, tile_id: i32) -> Self {
        BlockPlanterItem { props: ItemProps::new(n), tile_id }
    }
}

impl Item for BlockPlanterItem {
    item_props!();
}
