//! `pc-world`: the game's rules, shared by the server and the client (Java: `net.minecraft.world`, without the
//! server's own classes).
//!
//! Blocks, items, materials, entities and their behaviour, chunks, the level's shared core, biomes, dimensions, noise,
//! light and pathfinding live here, because both sides run them: the server for everything, the client for its own
//! player's movement, for what it predicts and for what it draws (block shapes, biome colours, the sky's dimension).
//! What only one side does (ticking a whole level, spawning, tracking; screens, rendering) lives in pc-server or
//! pc-client and calls in here.
//!
//! The port map (docs/port-map.tsv) says which Java class goes to which module, and which work package ports it.

pub mod biome;
pub mod block;
pub mod block_entity;
pub mod chunk;
pub mod dimension;
pub mod entity;
pub mod ids;
pub mod inventory;
pub mod item;
pub mod level;
pub mod light;
pub mod locale;
pub mod material;
pub mod pathfinder;
pub mod progress;
pub mod saved_data;
pub mod shared_constants;
pub mod stats;
pub mod synth;
