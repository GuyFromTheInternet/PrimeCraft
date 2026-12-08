//! `world.item.BoatItem`: puts a boat on the block the player looks at, water included.

use super::bucket::use_ray;
use super::{Item, ItemProps, ItemStack, item_props};
use crate::entity::Entity;
use crate::entity::item::boat::Boat;
use crate::ids::block as tile;
use crate::level::Level;
use pc_core::HitResult;

pub struct BoatItem {
    props: ItemProps,
}

impl BoatItem {
    /// Stacks of one.
    pub fn new(n: i32) -> Self {
        BoatItem { props: ItemProps::new(n).set_max_stack_size(1) }
    }
}

impl Item for BoatItem {
    item_props!();

    /// `use`: a boat on top of the block the ray meets (water included; in a snow layer's place). The stack shrinks
    /// in the client's level too, where no boat is made.
    fn use_(&self, stack: ItemStack, level: &mut Level, player: &mut dyn Entity) -> ItemStack {
        let (from, to) = use_ray(player.base());
        let Some(HitResult::Tile { x: xt, y: mut yt, z: zt, .. }) = level.clip(from, to, true, false) else {
            return stack;
        };
        if !level.is_online {
            if level.get_tile(xt, yt, zt) == tile::TOP_SNOW {
                yt -= 1;
            }
            let boat = Boat::new(level, (xt as f32 + 0.5) as f64, (yt as f32 + 1.0) as f64, (zt as f32 + 0.5) as f64);
            level.add_entity(Box::new(boat));
        }
        let mut stack = stack;
        stack.count -= 1;
        stack
    }
}
