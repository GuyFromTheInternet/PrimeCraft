//! `world.item.SaddleItem`: saddles a pig, used on it or hit with.

use super::{Item, ItemProps, ItemStack, item_props};
use crate::entity::Entity;
use crate::entity::animal::pig::Pig;

pub struct SaddleItem {
    props: ItemProps,
}

impl SaddleItem {
    /// Stacks of one.
    pub fn new(n: i32) -> Self {
        SaddleItem { props: ItemProps::new(n).set_max_stack_size(1) }
    }
}

impl Item for SaddleItem {
    item_props!();

    /// `interactEnemy`: a pig without a saddle gets this one.
    fn interact_enemy(&self, stack: &mut ItemStack, mob: &mut dyn Entity) {
        if let Some(pig) = mob.downcast_mut::<Pig>() {
            if !pig.has_saddle() {
                pig.set_saddle(true);
                stack.count -= 1;
            }
        }
    }

    /// `hurtEnemy`: hitting a pig saddles it as well.
    fn hurt_enemy(&self, stack: &mut ItemStack, mob: &mut dyn Entity, attacker: &mut dyn Entity) -> bool {
        let _ = attacker;
        self.interact_enemy(stack, mob);
        true
    }
}
