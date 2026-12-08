//! Tall grass and ferns (Java: `net.minecraft.world.level.levelgen.feature.TallgrassFeature`): 128 tries round the
//! first ground below a spot.

use super::Feature;
use pc_core::JavaRandom;
use pc_world::block::blocks;
use pc_world::ids::block;
use pc_world::level::Level;

/// `TallgrassFeature(tile, type)`: `type` is the data, 1 for grass and 2 for a fern.
#[derive(Clone, Copy, Debug)]
pub struct TallgrassFeature {
    tile: i32,
    type_: i32,
}

impl TallgrassFeature {
    /// `new TallgrassFeature(tile, type)`.
    pub fn new(tile: i32, type_: i32) -> Self {
        Self { tile, type_ }
    }
}

impl Feature for TallgrassFeature {
    /// Goes down through air and leaves to the ground first, then scatters as the flowers do.
    fn place(&mut self, level: &mut Level, random: &mut JavaRandom, x: i32, mut y: i32, z: i32) -> bool {
        loop {
            let t = level.get_tile(x, y, z);
            if !((t == 0 || t == block::LEAVES) && y > 0) {
                break;
            }
            y -= 1;
        }
        for _ in 0..128 {
            let x2 = x + random.next_int_bounded(8) - random.next_int_bounded(8);
            let y2 = y + random.next_int_bounded(4) - random.next_int_bounded(4);
            let z2 = z + random.next_int_bounded(8) - random.next_int_bounded(8);
            if level.is_empty_tile(x2, y2, z2) && blocks().block(self.tile).can_survive(level, x2, y2, z2) {
                level.set_tile_and_data_no_update(x2, y2, z2, self.tile, self.type_);
            }
        }
        true
    }
}
