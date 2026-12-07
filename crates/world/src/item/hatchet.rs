//! `world.item.HatchetItem`: the axe, fast on planks, bookshelves, logs and chests.

use super::digger::{DiggerItem, digger_methods};
use super::{Item, ItemProps, Tier, item_props};
use crate::ids::block as ids;

/// `HatchetItem.diggables`.
pub const DIGGABLES: [i32; 4] = [ids::WOOD, ids::BOOKSHELF, ids::TREE_TRUNK, ids::CHEST];

pub struct HatchetItem {
    props: ItemProps,
    pub digger: DiggerItem,
}

impl HatchetItem {
    pub fn new(n: i32, tier: Tier) -> Self {
        let (props, digger) = DiggerItem::new(n, 3, tier, &DIGGABLES);
        HatchetItem { props, digger }
    }
}

impl Item for HatchetItem {
    item_props!();
    digger_methods!();
}
