//! `world.item.PaintingItem`: hangs a painting on a block's side.

use super::{Item, ItemProps, ItemStack, item_props};
use crate::entity::Entity;
use crate::entity::painting::Painting;
use crate::level::Level;

pub struct PaintingItem {
    props: ItemProps,
}

impl PaintingItem {
    pub fn new(n: i32) -> Self {
        PaintingItem { props: ItemProps::new(n) }
    }
}

impl Item for PaintingItem {
    item_props!();

    /// `useOn`: on a block's side, a painting facing out from it, if one fits there. It counts as used even when none
    /// does.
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
        let _ = player;
        if face == 0 || face == 1 {
            return false;
        }
        let dir = match face {
            4 => 1,
            3 => 2,
            5 => 3,
            _ => 0,
        };
        let painting = Painting::new(level, x, y, z, dir);
        if painting.survives(level) {
            if !level.is_online {
                level.add_entity(Box::new(painting));
            }
            stack.count -= 1;
        }
        true
    }
}
