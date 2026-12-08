//! `world.item.FlintAndSteelItem`: lights a fire in the empty place across the face.

use super::block::relative_to_face;
use super::{Item, ItemProps, ItemStack, item_props};
use crate::entity::Entity;
use crate::ids::block as tile;
use crate::level::Level;

pub struct FlintAndSteelItem {
    props: ItemProps,
}

impl FlintAndSteelItem {
    /// Stacks of one, 64 uses.
    pub fn new(n: i32) -> Self {
        FlintAndSteelItem { props: ItemProps::new(n).set_max_stack_size(1).set_max_damage(64) }
    }
}

impl Item for FlintAndSteelItem {
    item_props!();

    /// `useOn`: fire in the place across the face if it is air. It wears by one either way.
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
        let (x, y, z) = relative_to_face(face, x, y, z);
        let t = level.get_tile(x, y, z);
        if t == 0 {
            let pitch = level.item_random.next_float() * 0.4 + 0.8;
            level.play_sound(x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5, "fire.ignite", 1.0, pitch);
            level.set_tile(x, y, z, tile::FIRE);
        }
        stack.hurt(1, Some(player));
        true
    }
}
