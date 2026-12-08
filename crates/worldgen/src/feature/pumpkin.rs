//! Pumpkins (Java: `net.minecraft.world.level.levelgen.feature.PumpkinFeature`): 64 tries round a spot, on grass,
//! each facing a random way.

use super::Feature;
use pc_core::JavaRandom;
use pc_world::block::blocks;
use pc_world::ids::block;
use pc_world::level::Level;

/// `PumpkinFeature`.
#[derive(Clone, Copy, Debug, Default)]
pub struct PumpkinFeature;

impl Feature for PumpkinFeature {
    fn place(&mut self, level: &mut Level, random: &mut JavaRandom, x: i32, y: i32, z: i32) -> bool {
        for _ in 0..64 {
            let x2 = x + random.next_int_bounded(8) - random.next_int_bounded(8);
            let y2 = y + random.next_int_bounded(4) - random.next_int_bounded(4);
            let z2 = z + random.next_int_bounded(8) - random.next_int_bounded(8);
            if level.is_empty_tile(x2, y2, z2)
                && level.get_tile(x2, y2 - 1, z2) == block::GRASS
                && blocks().block(block::PUMPKIN).may_place(level, x2, y2, z2)
            {
                let facing = random.next_int_bounded(4);
                level.set_tile_and_data_no_update(x2, y2, z2, block::PUMPKIN, facing);
            }
        }
        true
    }
}
