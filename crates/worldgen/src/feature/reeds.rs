//! Reeds (Java: `net.minecraft.world.level.levelgen.feature.ReedsFeature`): 20 tries at one height, beside water.

use super::Feature;
use pc_core::JavaRandom;
use pc_world::block::blocks;
use pc_world::ids::block;
use pc_world::level::Level;
use pc_world::material;

/// `ReedsFeature`.
#[derive(Clone, Copy, Debug, Default)]
pub struct ReedsFeature;

impl Feature for ReedsFeature {
    /// A stalk of 2 to 4 where the block is empty and water is beside the block below; each piece goes in only where
    /// reeds can stay.
    fn place(&mut self, level: &mut Level, random: &mut JavaRandom, x: i32, y: i32, z: i32) -> bool {
        for _ in 0..20 {
            let x2 = x + random.next_int_bounded(4) - random.next_int_bounded(4);
            let y2 = y;
            let z2 = z + random.next_int_bounded(4) - random.next_int_bounded(4);
            if level.is_empty_tile(x2, y2, z2)
                && (*level.get_material(x2 - 1, y2 - 1, z2) == material::WATER
                    || *level.get_material(x2 + 1, y2 - 1, z2) == material::WATER
                    || *level.get_material(x2, y2 - 1, z2 - 1) == material::WATER
                    || *level.get_material(x2, y2 - 1, z2 + 1) == material::WATER)
            {
                let inner = random.next_int_bounded(3) + 1;
                let h = 2 + random.next_int_bounded(inner);
                for yy in 0..h {
                    if blocks().block(block::REEDS).can_survive(level, x2, y2 + yy, z2) {
                        level.set_tile_no_update(x2, y2 + yy, z2, block::REEDS);
                    }
                }
            }
        }
        true
    }
}
