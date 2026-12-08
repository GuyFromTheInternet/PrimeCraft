//! A spring of lava in the Nether's rock (Java: `net.minecraft.world.level.levelgen.feature.HellSpringFeature`).

use super::Feature;
use pc_core::JavaRandom;
use pc_world::block::blocks;
use pc_world::ids::block;
use pc_world::level::Level;

/// `HellSpringFeature(tile)`: flowing lava.
#[derive(Clone, Copy, Debug)]
pub struct HellSpringFeature {
    tile: i32,
}

impl HellSpringFeature {
    /// `new HellSpringFeature(tile)`.
    pub fn new(tile: i32) -> Self {
        Self { tile }
    }
}

impl Feature for HellSpringFeature {
    /// Needs Nether rock above, on four of the five other sides, and air on the fifth (below counts). Ticks at once as
    /// [`super::SpringFeature`] does, with the same reasoning about the random.
    fn place(&mut self, level: &mut Level, _random: &mut JavaRandom, x: i32, y: i32, z: i32) -> bool {
        if level.get_tile(x, y + 1, z) != block::HELL_ROCK {
            return false;
        }
        if level.get_tile(x, y, z) != 0 && level.get_tile(x, y, z) != block::HELL_ROCK {
            return false;
        }
        let mut rock_count = 0;
        if level.get_tile(x - 1, y, z) == block::HELL_ROCK {
            rock_count += 1;
        }
        if level.get_tile(x + 1, y, z) == block::HELL_ROCK {
            rock_count += 1;
        }
        if level.get_tile(x, y, z - 1) == block::HELL_ROCK {
            rock_count += 1;
        }
        if level.get_tile(x, y, z + 1) == block::HELL_ROCK {
            rock_count += 1;
        }
        if level.get_tile(x, y - 1, z) == block::HELL_ROCK {
            rock_count += 1;
        }
        let mut hole_count = 0;
        if level.is_empty_tile(x - 1, y, z) {
            hole_count += 1;
        }
        if level.is_empty_tile(x + 1, y, z) {
            hole_count += 1;
        }
        if level.is_empty_tile(x, y, z - 1) {
            hole_count += 1;
        }
        if level.is_empty_tile(x, y, z + 1) {
            hole_count += 1;
        }
        if level.is_empty_tile(x, y - 1, z) {
            hole_count += 1;
        }
        if rock_count == 4 && hole_count == 1 {
            level.set_tile(x, y, z, self.tile);
            level.insta_tick = true;
            blocks().block(self.tile).tick(level, x, y, z);
            level.insta_tick = false;
        }
        true
    }
}
