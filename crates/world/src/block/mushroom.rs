//! `world.level.tile.Mushroom`: the brown and red mushrooms, which live in the dark on solid blocks and spread.

use super::bush::{BUSH_RENDER_SHAPE, bush_methods, bush_props, bush_shape_methods};
use super::{Block, BlockProps, blocks};
use crate::level::Level;

pub struct MushroomBlock {
    props: BlockProps,
}

impl MushroomBlock {
    pub fn new(id: i32) -> Self {
        let ss = 0.2f32;
        MushroomBlock {
            props: bush_props(id).set_shape(0.5 - ss, 0.0, 0.5 - ss, 0.5 + ss, ss * 2.0, 0.5 + ss).set_ticking(true),
        }
    }
}

impl Block for MushroomBlock {
    block_props!();
    bush_shape_methods!();
    bush_methods!(mushroom_may_place_on, own_tick_and_survive);

    /// One time in a hundred, a mushroom on a random empty place next to it, one up or down, where one can live.
    /// Unlike other plants it does not check its own survival on a random tick. The second pair of draws moved `x` and
    /// `z`, which nothing read after; they are kept for the random's sake.
    fn tick(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        if level.random.next_int_bounded(100) == 0 {
            let x2 = x + level.random.next_int_bounded(3) - 1;
            let y2 = y + level.random.next_int_bounded(2) - level.random.next_int_bounded(2);
            let z2 = z + level.random.next_int_bounded(3) - 1;
            if level.is_empty_tile(x2, y2, z2) && self.can_survive(level, x2, y2, z2) {
                let _ = level.random.next_int_bounded(3);
                let _ = level.random.next_int_bounded(3);
                if level.is_empty_tile(x2, y2, z2) && self.can_survive(level, x2, y2, z2) {
                    level.set_tile(x2, y2, z2, self.props.id);
                }
            }
        }
    }

    /// Within the world's height, light under 13, and a solid block below.
    fn can_survive(&self, level: &Level, x: i32, y: i32, z: i32) -> bool {
        if (0..128).contains(&y) {
            level.get_undarkened_raw_brightness(x, y, z) < 13 && mushroom_may_place_on(level.get_tile(x, y - 1, z))
        } else {
            false
        }
    }

    fn get_render_shape(&self) -> i32 {
        BUSH_RENDER_SHAPE
    }
}

/// `Mushroom.mayPlaceOn`: any solid block.
fn mushroom_may_place_on(tile: i32) -> bool {
    blocks().solid[tile as usize]
}
