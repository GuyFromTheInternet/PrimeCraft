//! `world.item.SnowballItem`: the snowball, thrown.

use super::{Item, ItemProps, ItemStack, item_props};
use crate::entity::Entity;
use crate::entity::projectile::snowball::Snowball;
use crate::level::Level;

pub struct SnowballItem {
    props: ItemProps,
}

impl SnowballItem {
    /// Stacks of sixteen.
    pub fn new(n: i32) -> Self {
        SnowballItem { props: ItemProps::new(n).set_max_stack_size(16) }
    }
}

impl Item for SnowballItem {
    item_props!();

    /// `use`: one is thrown the way the player looks.
    fn use_(&self, stack: ItemStack, level: &mut Level, player: &mut dyn Entity) -> ItemStack {
        let mut stack = stack;
        stack.count -= 1;
        let pitch = 0.4 / (level.item_random.next_float() * 0.4 + 0.8);
        level.play_sound_at(player, "random.bow", 0.5, pitch);
        if !level.is_online {
            if let Some(mob) = player.as_mob() {
                let thrown = Snowball::new_thrown(level, mob);
                level.add_entity(Box::new(thrown));
            }
        }
        stack
    }
}
