//! `world.item.HoeItem`: the hoe, which turns grass and dirt to farmland.

use super::block::play_place_sound;
use super::item::block;
use super::{Item, ItemProps, ItemStack, Tier, item_props};
use crate::entity::Entity;
use crate::ids::block as tile;
use crate::level::Level;

pub struct HoeItem {
    props: ItemProps,
}

impl HoeItem {
    /// Stacks of one, with the tier's uses.
    pub fn new(n: i32, tier: Tier) -> Self {
        HoeItem { props: ItemProps::new(n).set_max_stack_size(1).set_max_damage(tier.get_uses()) }
    }
}

impl Item for HoeItem {
    item_props!();

    fn is_hand_equipped(&self) -> bool {
        true
    }

    /// `useOn`: grass with air above, used on any face but the bottom, or dirt whatever the face or what is above it
    /// (b1.7.3's test lets dirt through either way), becomes farmland, and the hoe wears by one.
    fn use_on(
        &self,
        stack: &mut ItemStack,
        player: &mut dyn Entity,
        level: &mut Level,
        x: i32,
        y: i32,
        z: i32,
        face: i32,
    ) -> bool {
        let target_type = level.get_tile(x, y, z);
        let above = level.get_tile(x, y + 1, z);
        if (face == 0 || above != 0 || target_type != tile::GRASS) && target_type != tile::DIRT {
            return false;
        }
        play_place_sound(level, block(tile::FARMLAND), x, y, z);
        if level.is_online {
            return true;
        }
        level.set_tile(x, y, z, tile::FARMLAND);
        stack.hurt(1, Some(player));
        true
    }
}
