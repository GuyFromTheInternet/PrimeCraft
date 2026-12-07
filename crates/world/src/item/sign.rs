//! `world.item.SignItem`: places a standing sign on a block's top, facing the player, or a wall sign on its side, then
//! opens the sign's text for writing.

use super::block::relative_to_face;
use super::item::block;
use super::{Item, ItemProps, ItemStack, item_props};
use crate::entity::Entity;
use crate::ids::block as tile;
use crate::level::Level;
use pc_core::mth;

pub struct SignItem {
    props: ItemProps,
}

impl SignItem {
    /// Stacks of one.
    pub fn new(n: i32) -> Self {
        SignItem { props: ItemProps::new(n).set_max_stack_size(1) }
    }
}

impl Item for SignItem {
    item_props!();

    /// `useOn`: on a solid block's top or side, where a sign may go. A standing sign's data is the player's facing in
    /// sixteenths, a wall sign's the face.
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
        if face == 0 {
            return false;
        }
        if !level.get_material(x, y, z).is_solid() {
            return false;
        }
        let (x, y, z) = relative_to_face(face, x, y, z);
        if !block(tile::SIGN).may_place(level, x, y, z) {
            return false;
        }
        if face == 1 {
            let data = mth::floor_f64(((player.base().y_rot + 180.0) * 16.0 / 360.0) as f64 + 0.5) & 15;
            level.set_tile_and_data(x, y, z, tile::SIGN, data);
        } else {
            level.set_tile_and_data(x, y, z, tile::WALL_SIGN, face);
        }
        stack.count -= 1;
        if level.get_tile_entity_mut(x, y, z).is_some() {
            if let Some(player) = player.as_player_mut() {
                player.open_text_edit(level, x, y, z);
            }
        }
        true
    }
}
