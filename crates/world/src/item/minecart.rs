//! `world.item.MinecartItem`: puts a minecart (plain, chest or furnace, by type) on a rail.

use super::{Item, ItemProps, ItemStack, item_props};
use crate::entity::Entity;
use crate::entity::item::minecart::{Minecart, is_rail_tile};
use crate::level::Level;

pub struct MinecartItem {
    props: ItemProps,
    pub type_: i32,
}

impl MinecartItem {
    /// Stacks of one.
    pub fn new(n: i32, type_: i32) -> Self {
        MinecartItem { props: ItemProps::new(n).set_max_stack_size(1), type_ }
    }
}

impl Item for MinecartItem {
    item_props!();

    /// `useOn`: on a rail, a minecart at the rail's centre.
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
        let _ = (player, face);
        let target_type = level.get_tile(x, y, z);
        if is_rail_tile(target_type) {
            if !level.is_online {
                let cart = Minecart::new(
                    level,
                    (x as f32 + 0.5) as f64,
                    (y as f32 + 0.5) as f64,
                    (z as f32 + 0.5) as f64,
                    self.type_,
                );
                level.add_entity(Box::new(cart));
            }
            stack.count -= 1;
            true
        } else {
            false
        }
    }
}
