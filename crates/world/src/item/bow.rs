//! `world.item.BowItem`: the bow. In b1.7.3 it shoots at once, with no drawing back, if the player has an arrow.

use super::{Item, ItemProps, ItemStack, item_props};
use crate::entity::Entity;
use crate::entity::projectile::arrow::Arrow;
use crate::ids::item;
use crate::level::Level;

pub struct BowItem {
    props: ItemProps,
}

impl BowItem {
    /// Stacks of one.
    pub fn new(n: i32) -> Self {
        BowItem { props: ItemProps::new(n).set_max_stack_size(1) }
    }
}

impl Item for BowItem {
    item_props!();

    /// `use`: uses up an arrow from the inventory and shoots it.
    fn use_(&self, stack: ItemStack, level: &mut Level, player: &mut dyn Entity) -> ItemStack {
        let Some(p) = player.as_player_mut() else { return stack };
        if p.player_mut().inventory.remove_resource(item::ARROW) {
            let pitch = 1.0 / (level.item_random.next_float() * 0.4 + 0.8);
            level.play_sound_at(p.as_entity(), "random.bow", 1.0, pitch);
            if !level.is_online {
                let arrow = Arrow::new_shot(level, p);
                level.add_entity(Box::new(arrow));
            }
        }
        stack
    }
}
