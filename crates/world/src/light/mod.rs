//! Light (Java: `world.level.LightLayer`, `LightUpdate` and the light parts of `Level` and `LevelChunk`). The light
//! engine is WP08's; this holds what the level's shared code needs before it: the two layers, and the part of
//! `LightColor` that `Level.getLightColor` uses.

pub mod light_color;
pub mod light_layer;

pub use light_layer::LightLayer;
