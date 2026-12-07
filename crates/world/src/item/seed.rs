//! `world.item.SeedItem`: seeds, which plant their crop on farmland.

use super::{Item, ItemProps, ItemStack, item_props};
use crate::entity::Entity;
use crate::ids::block as tile;
use crate::level::Level;

pub struct SeedItem {
    props: ItemProps,
    pub result_id: i32,
}

impl SeedItem {
    pub fn new(n: i32, result_id: i32) -> Self {
        SeedItem { props: ItemProps::new(n), result_id }
    }
}

impl Item for SeedItem {
    item_props!();

    /// `useOn`: on farmland's top with nothing above it, the crop goes above.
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
        if face != 1 {
            return false;
        }
        let target_type = level.get_tile(x, y, z);
        if target_type == tile::FARMLAND && level.is_empty_tile(x, y + 1, z) {
            level.set_tile(x, y + 1, z, self.result_id);
            stack.count -= 1;
            true
        } else {
            false
        }
    }
}
