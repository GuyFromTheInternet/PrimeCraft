//! A spring of water or lava in a wall of stone (Java: `net.minecraft.world.level.levelgen.feature.SpringFeature`).

use super::Feature;
use pc_core::JavaRandom;
use pc_world::block::blocks;
use pc_world::ids::block;
use pc_world::level::Level;

/// `SpringFeature(tile)`: flowing water or flowing lava.
#[derive(Clone, Copy, Debug)]
pub struct SpringFeature {
    tile: i32,
}

impl SpringFeature {
    /// `new SpringFeature(tile)`.
    pub fn new(tile: i32) -> Self {
        Self { tile }
    }
}

impl Feature for SpringFeature {
    /// Needs stone above and below, stone on three sides and air on the fourth. The liquid goes in with `setTile`, and
    /// then ticks at once with the level's insta-tick on, so it runs down the wall before population goes on.
    ///
    /// Java passed population's random to that first tick. A spring is a source, and a source's tick draws nothing;
    /// the ticks it starts draw from the level's random in Java too. So [`pc_world::block::Block::tick`], which draws
    /// from the level's random, makes the same blocks.
    fn place(&mut self, level: &mut Level, _random: &mut JavaRandom, x: i32, y: i32, z: i32) -> bool {
        if level.get_tile(x, y + 1, z) != block::ROCK {
            return false;
        }
        if level.get_tile(x, y - 1, z) != block::ROCK {
            return false;
        }
        if level.get_tile(x, y, z) != 0 && level.get_tile(x, y, z) != block::ROCK {
            return false;
        }
        let mut rock_count = 0;
        if level.get_tile(x - 1, y, z) == block::ROCK {
            rock_count += 1;
        }
        if level.get_tile(x + 1, y, z) == block::ROCK {
            rock_count += 1;
        }
        if level.get_tile(x, y, z - 1) == block::ROCK {
            rock_count += 1;
        }
        if level.get_tile(x, y, z + 1) == block::ROCK {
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
        if rock_count == 3 && hole_count == 1 {
            level.set_tile(x, y, z, self.tile);
            level.insta_tick = true;
            blocks().block(self.tile).tick(level, x, y, z);
            level.insta_tick = false;
        }
        true
    }
}
