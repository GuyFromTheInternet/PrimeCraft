//! A patch of one plant (Java: `net.minecraft.world.level.levelgen.feature.FlowerFeature`): flowers, roses and
//! mushrooms, scattered round a spot where the plant can stay.

use super::Feature;
use pc_core::JavaRandom;
use pc_world::block::blocks;
use pc_world::level::Level;

/// `FlowerFeature(tile)`: 64 tries within 7 across and 3 up or down.
#[derive(Clone, Copy, Debug)]
pub struct FlowerFeature {
    tile: i32,
}

impl FlowerFeature {
    /// `new FlowerFeature(tile)`. `tile` is a bush: Java cast it to `Bush` to ask whether it can stay.
    pub fn new(tile: i32) -> Self {
        Self { tile }
    }
}

impl Feature for FlowerFeature {
    fn place(&mut self, level: &mut Level, random: &mut JavaRandom, x: i32, y: i32, z: i32) -> bool {
        for _ in 0..64 {
            let x2 = x + random.next_int_bounded(8) - random.next_int_bounded(8);
            let y2 = y + random.next_int_bounded(4) - random.next_int_bounded(4);
            let z2 = z + random.next_int_bounded(8) - random.next_int_bounded(8);
            if level.is_empty_tile(x2, y2, z2) && blocks().block(self.tile).can_survive(level, x2, y2, z2) {
                level.set_tile_no_update(x2, y2, z2, self.tile);
            }
        }
        true
    }
}
