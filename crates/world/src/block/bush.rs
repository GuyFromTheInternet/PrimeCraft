//! `world.level.tile.Bush`: small plants (flowers, and the base of saplings, tall grass, dead bushes, mushrooms and
//! crops), which pop off when the block under them or the light no longer suits them.

use super::{Block, BlockProps, tile_may_place};
use crate::ids::block as tile;
use crate::level::{Level, LevelSource};
use crate::material;
use pc_core::Aabb;

pub struct BushBlock {
    props: BlockProps,
}

impl BushBlock {
    pub fn new(id: i32) -> Self {
        BushBlock { props: bush_props(id) }
    }
}

/// The `Bush` constructor: a plant, ticking, 0.4 wide and 0.6 high.
pub fn bush_props(id: i32) -> BlockProps {
    let ss = 0.2f32;
    BlockProps::new(id, &material::PLANT, false).set_ticking(true).set_shape(
        0.5 - ss,
        0.0,
        0.5 - ss,
        0.5 + ss,
        ss * 3.0,
        0.5 + ss,
    )
}

/// The render shape of `Bush`: crossed squares.
pub const BUSH_RENDER_SHAPE: i32 = 1;

impl Block for BushBlock {
    block_props!();
    bush_methods!(bush_may_place_on);

    fn get_aabb(&self, _level: &dyn LevelSource, _x: i32, _y: i32, _z: i32) -> Option<Aabb> {
        None
    }

    fn is_solid_render(&self) -> bool {
        false
    }

    fn is_cube_shaped(&self) -> bool {
        false
    }

    fn get_render_shape(&self) -> i32 {
        BUSH_RENDER_SHAPE
    }
}

/// Implements `Bush`'s overrides of the shape methods in a subclass: no collision box, not solid, not a cube.
macro_rules! bush_shape_methods {
    () => {
        fn get_aabb(
            &self,
            _level: &dyn $crate::level::LevelSource,
            _x: i32,
            _y: i32,
            _z: i32,
        ) -> Option<pc_core::Aabb> {
            None
        }

        fn is_solid_render(&self) -> bool {
            false
        }

        fn is_cube_shaped(&self) -> bool {
            false
        }
    };
}
pub(crate) use bush_shape_methods;

/// `Bush.mayPlaceOn`: grass, dirt or farmland. Subclasses pass their own to [`bush_methods`].
pub fn bush_may_place_on(tile: i32) -> bool {
    tile == tile::GRASS || tile == tile::DIRT || tile == tile::FARMLAND
}

/// `Bush.mayPlace`: a replaceable place on a block `may_place_on` accepts.
pub fn bush_may_place(level: &Level, x: i32, y: i32, z: i32, may_place_on: fn(i32) -> bool) -> bool {
    tile_may_place(level, x, y, z) && may_place_on(level.get_tile(x, y - 1, z))
}

/// `Bush.canSurvive`: light of 8 or open sky, and a block `may_place_on` accepts below.
pub fn bush_can_survive(level: &Level, x: i32, y: i32, z: i32, may_place_on: fn(i32) -> bool) -> bool {
    (level.get_undarkened_raw_brightness(x, y, z) >= 8 || level.can_see_sky(x, y, z))
        && may_place_on(level.get_tile(x, y - 1, z))
}

/// `Bush.checkAlive`: a plant that cannot survive here drops itself and goes.
pub fn bush_check_alive<B: Block + ?Sized>(b: &B, level: &mut Level, x: i32, y: i32, z: i32) {
    if !b.can_survive(level, x, y, z) {
        let data = level.get_data(x, y, z);
        b.spawn_resources(level, x, y, z, data);
        level.set_tile(x, y, z, 0);
    }
}

/// Implements `Bush`'s `mayPlace`, `neighborChanged`, `tick` and `canSurvive` with the subclass's `mayPlaceOn`.
/// `own_tick` leaves out `tick`, and `own_tick_and_survive` leaves out `tick` and `canSurvive`, for subclasses that
/// override them.
macro_rules! bush_methods {
    ($may_place_on:expr) => {
        $crate::block::bush::bush_methods!($may_place_on, own_tick);

        fn tick(&self, level: &mut $crate::level::Level, x: i32, y: i32, z: i32) {
            $crate::block::bush::bush_check_alive(self, level, x, y, z);
        }
    };
    ($may_place_on:expr, own_tick) => {
        $crate::block::bush::bush_methods!($may_place_on, own_tick_and_survive);

        fn can_survive(&self, level: &$crate::level::Level, x: i32, y: i32, z: i32) -> bool {
            $crate::block::bush::bush_can_survive(level, x, y, z, $may_place_on)
        }
    };
    ($may_place_on:expr, own_tick_and_survive) => {
        fn may_place(&self, level: &$crate::level::Level, x: i32, y: i32, z: i32) -> bool {
            $crate::block::bush::bush_may_place(level, x, y, z, $may_place_on)
        }

        fn neighbor_changed(&self, level: &mut $crate::level::Level, x: i32, y: i32, z: i32, _type: i32) {
            $crate::block::bush::bush_check_alive(self, level, x, y, z);
        }
    };
}
pub(crate) use bush_methods;
