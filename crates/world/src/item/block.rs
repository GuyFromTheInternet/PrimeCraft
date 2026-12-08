//! `world.item.TileItem`: the item of a block. Every block without an item class of its own gets one, with the
//! block's id. It is drawn with the block's side texture and named after the block, and used on a block face it
//! places its block against that face.

use super::item::block;
use super::{Item, ItemProps, ItemStack, item_props};
use crate::block::{Block, Icon};
use crate::entity::Entity;
use crate::ids::block as tile;
use crate::level::Level;

pub struct BlockItem {
    props: ItemProps,
    tile_id: i32,
}

impl BlockItem {
    /// `new TileItem(id - 256)`: `n` is the block id less 256, so the item's id is the block's.
    pub fn new(n: i32) -> Self {
        BlockItem { props: ItemProps::new(n), tile_id: n + 256 }
    }

    pub fn get_tile_id(&self) -> i32 {
        self.tile_id
    }
}

/// `TileItem.getDescriptionId()`: the block's, whatever the item's own field says.
pub fn block_item_get_description_id(tile_id: i32) -> Option<String> {
    block(tile_id).get_description_id().map(str::to_owned)
}

impl Item for BlockItem {
    item_props!();

    fn get_icon(&self, aux_value: i32) -> Icon {
        let _ = aux_value;
        block(self.tile_id).get_texture(2)
    }

    fn has_block_icon(&self) -> bool {
        true
    }

    fn get_description_id(&self) -> Option<String> {
        block_item_get_description_id(self.tile_id)
    }

    fn get_description_id_for(&self, stack: &ItemStack) -> Option<String> {
        let _ = stack;
        block_item_get_description_id(self.tile_id)
    }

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
        block_item_use_on(self, self.tile_id, stack, player, level, x, y, z, face)
    }
}

/// The place next to a block across one of its faces: Java's six `if (face == n)` steps. Any other face leaves the
/// place as it is.
pub fn relative_to_face(face: i32, x: i32, y: i32, z: i32) -> (i32, i32, i32) {
    match face {
        0 => (x, y - 1, z),
        1 => (x, y + 1, z),
        2 => (x, y, z - 1),
        3 => (x, y, z + 1),
        4 => (x - 1, y, z),
        5 => (x + 1, y, z),
        _ => (x, y, z),
    }
}

/// `TileItem.useOn`: places the block against the face (in the place of a snow layer, as if on its top), with the
/// data the stack's aux value gives, unless the stack is empty, a solid block would go at the top of the world, or the
/// block may not go there. Whether the use counts, even when the block was not set.
#[allow(clippy::too_many_arguments)]
pub fn block_item_use_on(
    item: &dyn Item,
    tile_id: i32,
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
    let t = block(tile_id);
    if y == 127 && t.material().is_solid() {
        return false;
    }
    if level.may_place(tile_id, x, y, z, false, face) {
        if level.set_tile_and_data(x, y, z, tile_id, item.get_level_data_for_aux_value(stack.get_aux_value())) {
            t.set_placed_on_face(level, x, y, z, face);
            t.set_placed_by(level, x, y, z, player);
            play_place_sound(level, t, x, y, z);
            stack.count -= 1;
        }
        true
    } else {
        false
    }
}

/// The sound of a block put in place: its step sound, louder by half the way to full volume and a little lower.
pub(crate) fn play_place_sound(level: &mut Level, t: &dyn Block, x: i32, y: i32, z: i32) {
    let sound = t.props().sound_type;
    level.play_sound(
        (x as f32 + 0.5) as f64,
        (y as f32 + 0.5) as f64,
        (z as f32 + 0.5) as f64,
        sound.get_step_sound(),
        (sound.get_volume() + 1.0) / 2.0,
        sound.get_pitch() * 0.8,
    );
}

/// Implements the `TileItem` methods a subclass inherits unchanged: `hasBlockIcon`, both `getDescriptionId`s and
/// `useOn`. With `own_description_for`, it leaves out `getDescriptionId(ItemInstance)` for a class that overrides it.
/// The struct needs a `tile_id` field.
macro_rules! block_item_methods {
    () => {
        $crate::item::block::block_item_methods!(own_description_for);

        fn get_description_id_for(&self, stack: &$crate::item::ItemStack) -> Option<String> {
            let _ = stack;
            $crate::item::block::block_item_get_description_id(self.tile_id)
        }
    };
    (own_description_for) => {
        fn has_block_icon(&self) -> bool {
            true
        }

        fn get_description_id(&self) -> Option<String> {
            $crate::item::block::block_item_get_description_id(self.tile_id)
        }

        fn use_on(
            &self,
            stack: &mut $crate::item::ItemStack,
            player: &mut dyn $crate::entity::Entity,
            level: &mut $crate::level::Level,
            x: i32,
            y: i32,
            z: i32,
            face: i32,
        ) -> bool {
            $crate::item::block::block_item_use_on(self, self.tile_id, stack, player, level, x, y, z, face)
        }
    };
}
pub(crate) use block_item_methods;
