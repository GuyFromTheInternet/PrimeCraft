//! `pc-server`: the authoritative game (Java: `net.minecraft.server`, and the behaviour half of
//! `net.minecraft.world`).
//!
//! The server owns the truth: levels, chunks and their saving, every entity and its AI, block ticks, weather, time,
//! and each player's session. Clients only ever see what it sends them. Singleplayer runs this same crate on a
//! thread in the client's process ([`start_integrated`]); the dedicated server runs it alone ([`run_dedicated`]).

pub mod chunk_cache;
pub mod command;
pub mod dedicated;
pub mod effects;
pub mod hub;
pub mod integrated;
pub mod net;
pub mod player_packet_listener;
pub mod player_view_map;
pub mod server;
pub mod server_game_mode;
pub mod server_level;
pub mod server_level_listener;
pub mod server_player;
pub mod server_players;
pub mod server_properties;
pub mod stats;
pub mod tracker;
pub mod world_hash;

pub use dedicated::run_dedicated;
pub use integrated::{IntegratedServer, start_integrated};
pub use server::{MinecraftServer, ServerKind, ServerOptions};
