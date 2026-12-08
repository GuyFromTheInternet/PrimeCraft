//! Cacti (Java: `net.minecraft.world.level.levelgen.feature.CactusFeature`): 10 tries round a spot in the desert.

use super::Feature;
use pc_core::JavaRandom;
use pc_world::block::blocks;
use pc_world::ids::block;
use pc_world::level::Level;

/// `CactusFeature`.
#[derive(Clone, Copy, Debug, Default)]
pub struct CactusFeature;

impl Feature for CactusFeature {
    /// A cactus of 1 to 3 where the block is empty; each piece goes in only where a cactus can stay.
    fn place(&mut self, level: &mut Level, random: &mut JavaRandom, x: i32, y: i32, z: i32) -> bool {
        for _ in 0..10 {
            let x2 = x + random.next_int_bounded(8) - random.next_int_bounded(8);
            let y2 = y + random.next_int_bounded(4) - random.next_int_bounded(4);
            let z2 = z + random.next_int_bounded(8) - random.next_int_bounded(8);
            if level.is_empty_tile(x2, y2, z2) {
                let inner = random.next_int_bounded(3) + 1;
                let h = 1 + random.next_int_bounded(inner);
                for yy in 0..h {
                    if blocks().block(block::CACTUS).can_survive(level, x2, y2 + yy, z2) {
                        level.set_tile_no_update(x2, y2 + yy, z2, block::CACTUS);
                    }
                }
            }
        }
        true
    }
}
