//! `world.level.tile.EntityTile`: the base of blocks with a block entity (chest, furnace, dispenser, sign, mob
//! spawner, note block, jukebox, moving piston). Placing one makes its block entity; removing it drops it.

use super::{Block, BlockProps, tile_on_place, tile_on_remove};
use crate::level::Level;
use crate::material::Material;

/// The `EntityTile` constructor: `Tile`'s, and `isEntityTile[id] = true`.
pub fn entity_tile_props(id: i32, material: &'static Material, solid_render: bool) -> BlockProps {
    BlockProps::new(id, material, solid_render).entity_tile()
}

/// `EntityTile.onPlace`: the new block's block entity goes into the level.
pub fn entity_tile_on_place<B: Block + ?Sized>(b: &B, level: &mut Level, x: i32, y: i32, z: i32) {
    tile_on_place(b, level, x, y, z);
    if let Some(entity) = b.new_tile_entity() {
        level.set_tile_entity(x, y, z, entity);
    }
}

/// `EntityTile.onRemove`: the block entity goes too.
pub fn entity_tile_on_remove<B: Block + ?Sized>(b: &B, level: &mut Level, x: i32, y: i32, z: i32) {
    tile_on_remove(b, level, x, y, z);
    level.remove_tile_entity(x, y, z);
}

/// Implements `EntityTile`'s `onPlace` and `onRemove` and its `newTileEntity` with a placeholder block entity of the
/// given save id. WP05 replaces the placeholder with the real block entity.
macro_rules! entity_tile_methods {
    ($save_id:expr) => {
        fn on_place(&self, level: &mut $crate::level::Level, x: i32, y: i32, z: i32) {
            $crate::block::entity::entity_tile_on_place(self, level, x, y, z);
        }

        fn on_remove(&self, level: &mut $crate::level::Level, x: i32, y: i32, z: i32) {
            $crate::block::entity::entity_tile_on_remove(self, level, x, y, z);
        }

        fn new_tile_entity(&self) -> Option<Box<dyn $crate::block_entity::BlockEntity>> {
            // WP05: the block entity of this kind, in place of the placeholder.
            Some(Box::new($crate::block_entity::PlaceholderBlockEntity::new($save_id)))
        }
    };
}
pub(crate) use entity_tile_methods;
