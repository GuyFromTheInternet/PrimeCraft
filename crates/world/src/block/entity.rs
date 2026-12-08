//! `world.level.tile.EntityTile`: the base of blocks with a block entity (chest, furnace, dispenser, sign, mob
//! spawner, note block, jukebox, moving piston). Placing one makes its block entity; removing it drops it.

use super::{Block, BlockProps, tile_on_place, tile_on_remove};
use crate::entity::item::ItemEntity;
use crate::item::ItemStack;
use crate::level::{BlockRuntime, Level};
use crate::material::Material;
use pc_core::{JavaRandom, mth};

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

/// The contents of a chest, furnace or dispenser spilt as its block goes (their `onRemove`s, word for word): each
/// stack from a spot in the block, in handfuls of 10-30, thrown up and about. `random` picks the block's own random
/// out of the level's [`BlockRuntime`].
pub(crate) fn drop_container_items(
    level: &mut Level,
    random: fn(&mut BlockRuntime) -> &mut JavaRandom,
    x: i32,
    y: i32,
    z: i32,
    items: impl IntoIterator<Item = ItemStack>,
) {
    for mut item in items {
        let r = random(&mut level.block_runtime);
        let xo = r.next_float() * 0.8 + 0.1;
        let yo = r.next_float() * 0.8 + 0.1;
        let zo = r.next_float() * 0.8 + 0.1;
        while item.count > 0 {
            let r = random(&mut level.block_runtime);
            let mut count = r.next_int_bounded(21) + 10;
            if count > item.count {
                count = item.count;
            }
            item.count -= count;
            // `x + xo` is a float sum.
            let mut e = ItemEntity::new(
                level,
                (x as f32 + xo) as f64,
                (y as f32 + yo) as f64,
                (z as f32 + zo) as f64,
                ItemStack::new(item.id, count, item.get_aux_value()),
            );
            let pow = 0.05f32;
            let r = random(&mut level.block_runtime);
            e.xd = (r.next_gaussian() as f32 * pow) as f64;
            e.yd = (r.next_gaussian() as f32 * pow + 0.2) as f64;
            e.zd = (r.next_gaussian() as f32 * pow) as f64;
            level.add_entity(Box::new(e));
        }
    }
}

/// `Mth.floor(by.yRot * 4.0F / 360.0F + 0.5) & 3`: the quarter a placer faces, 0 south, 1 west, 2 north, 3 east.
pub(crate) fn placer_quarter(y_rot: f32) -> i32 {
    mth::floor_f64((y_rot * 4.0 / 360.0) as f64 + 0.5) & 3
}

/// Implements `EntityTile`'s `onPlace`, `onRemove` and `newTileEntity` (the block entity of the given save id). With
/// `keep_on_remove`, it leaves out `onRemove`, for a class that overrides it (and calls [`entity_tile_on_remove`] as
/// its `super`); with `new_only`, it leaves out `onPlace` too.
macro_rules! entity_tile_methods {
    ($save_id:expr) => {
        $crate::block::entity::entity_tile_methods!($save_id, keep_on_remove);

        fn on_remove(&self, level: &mut $crate::level::Level, x: i32, y: i32, z: i32) {
            $crate::block::entity::entity_tile_on_remove(self, level, x, y, z);
        }
    };
    ($save_id:expr, keep_on_remove) => {
        $crate::block::entity::entity_tile_methods!($save_id, new_only);

        fn on_place(&self, level: &mut $crate::level::Level, x: i32, y: i32, z: i32) {
            $crate::block::entity::entity_tile_on_place(self, level, x, y, z);
        }
    };
    ($save_id:expr, new_only) => {
        fn new_tile_entity(&self) -> Option<Box<dyn $crate::block_entity::BlockEntity>> {
            $crate::block_entity::create($save_id)
        }
    };
}
pub(crate) use entity_tile_methods;
