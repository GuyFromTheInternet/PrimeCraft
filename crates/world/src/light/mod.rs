//! Light (Java: `world.level.LightLayer`, `LightUpdate` and the light parts of `Level` and `LevelChunk`): the two
//! layers, what each block does to light ([`rules`]), the boxes the chunk code asks for ([`light_update`]), a new
//! chunk's light worked out on its own ([`chunk_light`]), the breadth-first engine that keeps the loaded chunks' light
//! settled ([`engine`]), b1.7.3's own drain for exact runs ([`b173`]), and the part of `LightColor` that
//! `Level.getLightColor` uses.
//!
//! The level holds the engine: [`crate::level::Level::update_light`] queues a box as b1.7.3 did, and
//! [`crate::level::Level::update_lights`] settles the light where b1.7.3 drained its queue. In exact runs the level
//! keeps b1.7.3's light instead ([`LightMode::B173`]): the same queue, drained by a port of b1.7.3's own code.

pub mod b173;
pub mod chunk_light;
pub mod engine;
pub mod light_color;
pub mod light_layer;
pub mod light_update;
pub mod rules;

pub use b173::LightMode;
pub use chunk_light::{ChunkLightScratch, LightState, light_chunk};
pub use engine::{LightEngine, LightStats};
pub use light_layer::LightLayer;
pub use light_update::{LightQueue, LightUpdate};
