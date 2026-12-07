//! `world.item.RedStoneItem`: redstone, which places redstone dust.

use super::block::relative_to_face;
use super::item::block;
use super::{Item, ItemProps, ItemStack, item_props};
use crate::entity::Entity;
use crate::ids::block as tile;
use crate::level::Level;

pub struct RedStoneItem {
    props: ItemProps,
}

impl RedStoneItem {
    pub fn new(n: i32) -> Self {
        RedStoneItem { props: ItemProps::new(n) }
    }
}

impl Item for RedStoneItem {
    item_props!();

    /// `useOn`: dust in the empty place across the face (or in a snow layer's place), where dust may go. It counts as
    /// used even when the dust may not go there.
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
        let (mut x, mut y, mut z) = (x, y, z);
        if level.get_tile(x, y, z) != tile::TOP_SNOW {
            (x, y, z) = relative_to_face(face, x, y, z);
            if !level.is_empty_tile(x, y, z) {
                return false;
            }
        }
        if block(tile::RED_STONE_DUST).may_place(level, x, y, z) {
            stack.count -= 1;
            level.set_tile(x, y, z, tile::RED_STONE_DUST);
        }
        true
    }
}
