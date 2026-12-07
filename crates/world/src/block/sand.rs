//! `world.level.tile.SandTile`: sand, which falls. `SandTile.instaFall` lives in the level's
//! [`crate::level::BlockRuntime`].

use super::{Block, BlockProps};
use crate::entity::item::FallingBlock;
use crate::level::Level;
use crate::material;

pub struct SandBlock {
    props: BlockProps,
}

impl SandBlock {
    pub fn new(id: i32) -> Self {
        SandBlock { props: sand_props(id) }
    }
}

/// The `SandTile` constructor, for it and gravel.
pub fn sand_props(id: i32) -> BlockProps {
    BlockProps::new(id, &material::SAND, true)
}

/// `SandTile.getTickDelay`.
pub const SAND_TICK_DELAY: i32 = 3;

/// Implements `SandTile`'s `onPlace`, `neighborChanged`, `tick` and `getTickDelay` in it and gravel: a check three
/// ticks after the block or a neighbour changes.
macro_rules! sand_methods {
    () => {
        fn on_place(&self, level: &mut $crate::level::Level, x: i32, y: i32, z: i32) {
            level.add_to_tick_next_tick(x, y, z, self.props.id, self.get_tick_delay());
        }

        fn neighbor_changed(&self, level: &mut $crate::level::Level, x: i32, y: i32, z: i32, _type: i32) {
            level.add_to_tick_next_tick(x, y, z, self.props.id, self.get_tick_delay());
        }

        fn tick(&self, level: &mut $crate::level::Level, x: i32, y: i32, z: i32) {
            $crate::block::sand::check_slide(self.props.id, level, x, y, z);
        }

        fn get_tick_delay(&self) -> i32 {
            $crate::block::sand::SAND_TICK_DELAY
        }
    };
}
pub(crate) use sand_methods;

impl Block for SandBlock {
    block_props!();
    sand_methods!();
}

/// `SandTile.checkSlide`: with nothing under it the block falls. With the chunks within 32 blocks loaded it becomes a
/// falling block entity, which is added before the block goes (PrimeCraft's order, so the two are never drawn at
/// once). Otherwise, and always while `instaFall` is set, it drops straight to the first thing below it, and is lost
/// if it reaches the bottom of the world.
pub fn check_slide(id: i32, level: &mut Level, x: i32, y: i32, z: i32) {
    if is_free(level, x, y - 1, z) && y >= 0 {
        let r = 32;
        if !level.block_runtime.sand_insta_fall && level.has_chunks_at(x - r, y - r, z - r, x + r, y + r, z + r) {
            // `x + 0.5F` is a float sum.
            let e = FallingBlock::new(
                level,
                (x as f32 + 0.5) as f64,
                (y as f32 + 0.5) as f64,
                (z as f32 + 0.5) as f64,
                id,
            );
            level.add_entity(Box::new(e));
            level.set_tile(x, y, z, 0);
        } else {
            level.set_tile(x, y, z, 0);
            let mut y = y;
            while is_free(level, x, y - 1, z) && y > 0 {
                y -= 1;
            }
            if y > 0 {
                level.set_tile(x, y, z, id);
            }
        }
    }
}

/// `SandTile.isFree`: whether a falling block falls through what is here: air, fire, water or lava.
pub fn is_free(level: &Level, x: i32, y: i32, z: i32) -> bool {
    let t = level.get_tile(x, y, z);
    if t == 0 || t == crate::ids::block::FIRE {
        return true;
    }
    let material = super::blocks().block(t).props().material;
    material == &material::WATER || material == &material::LAVA
}
