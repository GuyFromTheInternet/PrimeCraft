//! `world.item.ShearsItem`: shears, fast on webs, leaves and wool, wearing on leaves and webs. The sheep shears
//! itself when used with them (`Sheep.interact`).

use super::{Item, ItemProps, ItemStack, item_props};
use crate::block::Block;
use crate::entity::Entity;
use crate::ids::block as ids;

pub struct ShearsItem {
    props: ItemProps,
}

impl ShearsItem {
    /// Stacks of one, 238 uses.
    pub fn new(n: i32) -> Self {
        ShearsItem { props: ItemProps::new(n).set_max_stack_size(1).set_max_damage(238) }
    }
}

impl Item for ShearsItem {
    item_props!();

    /// Wears by one on leaves and webs; then `Item`'s, which does nothing.
    fn mine_block(&self, stack: &mut ItemStack, tile: i32, x: i32, y: i32, z: i32, attacker: &mut dyn Entity) -> bool {
        let _ = (x, y, z);
        if tile == ids::LEAVES || tile == ids::WEB {
            stack.hurt(1, Some(attacker));
        }
        false
    }

    fn can_destroy_special(&self, block: &dyn Block) -> bool {
        block.id() == ids::WEB
    }

    fn get_destroy_speed(&self, stack: &ItemStack, block: &dyn Block) -> f32 {
        let _ = stack;
        let id = block.id();
        if id == ids::WEB || id == ids::LEAVES {
            15.0
        } else if id == ids::CLOTH {
            5.0
        } else {
            1.0
        }
    }
}
