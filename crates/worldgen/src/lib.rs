//! `pc-worldgen`: world generation (Java: `net.minecraft.world.level.levelgen` without `synth`), bit-exact to b1.7.3
//! for the same seed, plus PrimeCraft's Konsent structure. Server side only.
//!
//! Generation splits in two, as in b1.7.3: *terrain* (a chunk's blocks from noise, surfaces and caves) depends only on
//! the seed and the chunk's position, so it runs on worker threads, many chunks at once; *population* (ores, trees,
//! lakes, springs, the Konsent, animals) writes into neighbouring chunks, so it runs on the level's owner, in the
//! order b1.7.3 runs it.
//!
//! Work packages WP03 (terrain) and WP09 (population) (docs/WORK_PACKAGES.md).
