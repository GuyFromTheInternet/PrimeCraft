//! A second glowstone feature (Java: `net.minecraft.world.level.levelgen.feature.HellPortalFeature`): despite its
//! name, b1.7.3's body is [`super::LightGemFeature`]'s, statement for statement, and the Nether uses it as such.

use super::Feature;
use pc_core::JavaRandom;
use pc_world::ids::block;
use pc_world::level::Level;

/// `HellPortalFeature`.
#[derive(Clone, Copy, Debug, Default)]
pub struct HellPortalFeature;

impl Feature for HellPortalFeature {
    /// Needs air with Nether rock above. Puts glowstone there, then makes 1500 tries in the 15 × 12 × 15 below: air
    /// that touches exactly one glowstone becomes glowstone, so the cluster grows down from the roof.
    fn place(&mut self, level: &mut Level, random: &mut JavaRandom, x: i32, y: i32, z: i32) -> bool {
        if !level.is_empty_tile(x, y, z) {
            return false;
        }
        if level.get_tile(x, y + 1, z) != block::HELL_ROCK {
            return false;
        }
        level.set_tile(x, y, z, block::LIGHT_GEM);
        for _ in 0..1500 {
            let xt = x + random.next_int_bounded(8) - random.next_int_bounded(8);
            let yt = y - random.next_int_bounded(12);
            let zt = z + random.next_int_bounded(8) - random.next_int_bounded(8);
            if level.get_tile(xt, yt, zt) == 0 {
                let mut count = 0;
                for j in 0..6 {
                    let tile = match j {
                        0 => level.get_tile(xt - 1, yt, zt),
                        1 => level.get_tile(xt + 1, yt, zt),
                        2 => level.get_tile(xt, yt - 1, zt),
                        3 => level.get_tile(xt, yt + 1, zt),
                        4 => level.get_tile(xt, yt, zt - 1),
                        _ => level.get_tile(xt, yt, zt + 1),
                    };
                    if tile == block::LIGHT_GEM {
                        count += 1;
                    }
                }
                if count == 1 {
                    level.set_tile(xt, yt, zt, block::LIGHT_GEM);
                }
            }
        }
        true
    }
}
