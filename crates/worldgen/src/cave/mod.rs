//! Cave carvers (Java: `LargeFeature`, `LargeCaveFeature`, `LargeHellCaveFeature`): tunnels carved into a chunk's raw
//! blocks after its surface is built, from chunks up to eight away. They depend only on the seed and the chunk's
//! position, so they run on worker threads with the rest of the terrain.

pub mod large_cave_feature;
pub mod large_feature;
pub mod large_hell_cave_feature;

pub use large_cave_feature::LargeCaveFeature;
pub use large_feature::LargeFeature;
pub use large_hell_cave_feature::LargeHellCaveFeature;
