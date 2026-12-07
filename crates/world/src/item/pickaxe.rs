//! `world.item.PickaxeItem`: fast on stone, ores and their blocks; its tier decides which ores it harvests.

use super::digger::{DiggerItem, digger_methods};
use super::{Item, ItemProps, Tier, item_props};
use crate::block::Block;
use crate::ids::block as ids;
use crate::material;

/// `PickaxeItem.diggables`.
pub const DIGGABLES: [i32; 17] = [
    ids::STONE_BRICK,
    ids::STONE_SLAB,
    ids::STONE_SLAB_HALF,
    ids::ROCK,
    ids::SAND_STONE,
    ids::MOSS_STONE,
    ids::IRON_ORE,
    ids::IRON_BLOCK,
    ids::COAL_ORE,
    ids::GOLD_BLOCK,
    ids::GOLD_ORE,
    ids::EMERALD_ORE,
    ids::EMERALD_BLOCK,
    ids::ICE,
    ids::HELL_ROCK,
    ids::LAPIS_ORE,
    ids::LAPIS_BLOCK,
];

pub struct PickaxeItem {
    props: ItemProps,
    pub digger: DiggerItem,
}

impl PickaxeItem {
    pub fn new(n: i32, tier: Tier) -> Self {
        let (props, digger) = DiggerItem::new(n, 2, tier, &DIGGABLES);
        PickaxeItem { props, digger }
    }
}

impl Item for PickaxeItem {
    item_props!();
    digger_methods!();

    fn can_destroy_special(&self, block: &dyn Block) -> bool {
        let level = self.digger.tier.get_level();
        match block.id() {
            ids::OBSIDIAN => level == 3,
            ids::EMERALD_BLOCK | ids::EMERALD_ORE => level >= 2,
            ids::GOLD_BLOCK | ids::GOLD_ORE => level >= 2,
            ids::IRON_BLOCK | ids::IRON_ORE => level >= 1,
            ids::LAPIS_BLOCK | ids::LAPIS_ORE => level >= 1,
            ids::RED_STONE_ORE | ids::RED_STONE_ORE_LIT => level >= 2,
            _ => *block.material() == material::STONE || *block.material() == material::METAL,
        }
    }
}
