//! Noise (Java: `net.minecraft.world.level.levelgen.synth`), bit-exact to b1.7.3: `ImprovedNoise`, `PerlinNoise`,
//! `SimplexNoise`, `PerlinSimplexNoise`. It lives in pc-world, not pc-worldgen, because the biome source runs on both
//! sides: the client colours grass and sky by biome.
//!
//! Every generator is immutable once made, so one copy can be shared by any number of threads. Java's methods that
//! filled an array they were handed take a slice here, and clear it as Java did. Java's empty `Synth` base class has no
//! counterpart.
//!
//! Work package WP03 (docs/WORK_PACKAGES.md).

pub mod improved_noise;
pub mod perlin_noise;
pub mod perlin_simplex_noise;
pub mod simplex_noise;

pub use improved_noise::ImprovedNoise;
pub use perlin_noise::PerlinNoise;
pub use perlin_simplex_noise::PerlinSimplexNoise;
pub use simplex_noise::SimplexNoise;
