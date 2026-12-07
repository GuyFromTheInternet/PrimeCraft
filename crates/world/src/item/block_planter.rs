//! `world.item.TilePlanterItem`: an item that places a block of another id (sugar canes, the cake, the repeater).

use super::block::{play_place_sound, relative_to_face};
use super::item::block;
use super::{Item, ItemProps, ItemStack, item_props};
use crate::entity::Entity;
use crate::ids::block as tile;
use crate::level::Level;

pub struct BlockPlanterItem {
    props: ItemProps,
    pub tile_id: i32,
}

impl BlockPlanterItem {
    pub fn new(n: i32, tile_id: i32) -> Self {
        BlockPlanterItem { props: ItemProps::new(n), tile_id }
    }
}

impl Item for BlockPlanterItem {
    item_props!();

    /// `useOn`: as a block item's, but with no data and no check of the world's top, and it counts as used whether
    /// or not the block could go there.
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
        let (mut x, mut y, mut z, mut face) = (x, y, z, face);
        if level.get_tile(x, y, z) == tile::TOP_SNOW {
            face = 0;
        } else {
            (x, y, z) = relative_to_face(face, x, y, z);
        }
        if stack.count == 0 {
            return false;
        }
        if level.may_place(self.tile_id, x, y, z, false, face) {
            let t = block(self.tile_id);
            if level.set_tile(x, y, z, self.tile_id) {
                t.set_placed_on_face(level, x, y, z, face);
                t.set_placed_by(level, x, y, z, player);
                play_place_sound(level, t, x, y, z);
                stack.count -= 1;
            }
        }
        true
    }
}
