//! `pc-server`: the authoritative game (Java: `net.minecraft.server`, and the behaviour half of
//! `net.minecraft.world`).
//!
//! The server owns the truth: levels, chunks and their saving, every entity and its AI, block ticks, weather, time,
//! and each player's session. Clients only ever see what it sends them. Singleplayer runs this same crate on a
//! thread in the client's process ([`start_integrated`]); the dedicated server runs it alone ([`run_dedicated`]).

pub mod dedicated;
pub mod integrated;
pub mod net;
pub mod server;
pub mod session;
pub mod stats;

pub use dedicated::run_dedicated;
pub use integrated::{IntegratedServer, start_integrated};
pub use server::MinecraftServer;
