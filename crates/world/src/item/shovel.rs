//! `world.item.ShovelItem`: fast on earth, sand, gravel and snow; harvests snow.

use super::digger::{DiggerItem, digger_methods};
use super::{Item, ItemProps, Tier, item_props};
use crate::block::Block;
use crate::ids::block as ids;

/// `ShovelItem.diggables`.
pub const DIGGABLES: [i32; 8] =
    [ids::GRASS, ids::DIRT, ids::SAND, ids::GRAVEL, ids::TOP_SNOW, ids::SNOW, ids::CLAY, ids::FARMLAND];

pub struct ShovelItem {
    props: ItemProps,
    pub digger: DiggerItem,
}

impl ShovelItem {
    pub fn new(n: i32, tier: Tier) -> Self {
        let (props, digger) = DiggerItem::new(n, 1, tier, &DIGGABLES);
        ShovelItem { props, digger }
    }
}

impl Item for ShovelItem {
    item_props!();
    digger_methods!();

    fn can_destroy_special(&self, block: &dyn Block) -> bool {
        let id = block.id();
        if id == ids::TOP_SNOW { true } else { id == ids::SNOW }
    }
}
