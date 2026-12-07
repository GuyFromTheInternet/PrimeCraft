//! The frame of the cave carvers (Java: `net.minecraft.world.level.levelgen.LargeFeature`): each chunk within eight of
//! the one being made gets a random seeded from the world seed and its position, and may start caves that reach in.

use crate::ChunkBlocks;
use pc_core::JavaRandom;

/// `LargeFeature`: something carved into a chunk's raw blocks from the chunks around it.
pub trait LargeFeature {
    /// `radius`: how many chunks away a feature may start and still reach this chunk.
    const RADIUS: i32 = 8;

    /// `addFeature(level, x, z, xOffs, zOffs, blocks)`: carve what chunk (`x`, `z`) starts into chunk
    /// (`x_offs`, `z_offs`). `random` was just seeded for chunk (`x`, `z`).
    fn add_feature(&self, random: &mut JavaRandom, x: i32, z: i32, x_offs: i32, z_offs: i32, blocks: &mut ChunkBlocks);

    /// `apply(chunkSource, level, xOffs, zOffs, blocks)`: carve chunk (`x_offs`, `z_offs`) of a world with `seed`.
    fn apply(&self, seed: i64, x_offs: i32, z_offs: i32, blocks: &mut ChunkBlocks) {
        large_feature_apply(self, seed, x_offs, z_offs, blocks);
    }
}

/// `LargeFeature.apply`. Java kept one `Random` in the feature and reseeded it here before any use, so a fresh one per
/// call draws the same numbers.
pub fn large_feature_apply<F: LargeFeature + ?Sized>(
    feature: &F,
    seed: i64,
    x_offs: i32,
    z_offs: i32,
    blocks: &mut ChunkBlocks,
) {
    let r = F::RADIUS;
    let mut random = JavaRandom::new(seed);
    let x_scale = random.next_long() / 2 * 2 + 1;
    let z_scale = random.next_long() / 2 * 2 + 1;
    let mut x = x_offs.wrapping_sub(r);
    while x <= x_offs.wrapping_add(r) {
        let mut z = z_offs.wrapping_sub(r);
        while z <= z_offs.wrapping_add(r) {
            random.set_seed((x as i64).wrapping_mul(x_scale).wrapping_add((z as i64).wrapping_mul(z_scale)) ^ seed);
            feature.add_feature(&mut random, x, z, x_offs, z_offs, blocks);
            z = z.wrapping_add(1);
        }
        x = x.wrapping_add(1);
    }
}
