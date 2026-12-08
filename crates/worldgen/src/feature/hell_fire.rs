//! Fires on the Nether's rock (Java: `net.minecraft.world.level.levelgen.feature.HellFireFeature`).

use super::Feature;
use pc_core::JavaRandom;
use pc_world::ids::block;
use pc_world::level::Level;

/// `HellFireFeature`.
#[derive(Clone, Copy, Debug, Default)]
pub struct HellFireFeature;

impl Feature for HellFireFeature {
    /// 64 tries within 7 across and 3 up or down: fire goes into air above Nether rock, with `setTile`.
    fn place(&mut self, level: &mut Level, random: &mut JavaRandom, x: i32, y: i32, z: i32) -> bool {
        for _ in 0..64 {
            let x2 = x + random.next_int_bounded(8) - random.next_int_bounded(8);
            let y2 = y + random.next_int_bounded(4) - random.next_int_bounded(4);
            let z2 = z + random.next_int_bounded(8) - random.next_int_bounded(8);
            if level.is_empty_tile(x2, y2, z2) && level.get_tile(x2, y2 - 1, z2) == block::HELL_ROCK {
                level.set_tile(x2, y2, z2, block::FIRE);
            }
        }
        true
    }
}
