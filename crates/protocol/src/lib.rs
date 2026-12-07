//! `pc-protocol`: how a client and a server talk (Java: `net.minecraft.network` and `network.packet`).
//!
//! Packets are Rust enums ([`ClientboundPacket`], [`ServerboundPacket`]). A [`Link`] carries them:
//!
//! - in singleplayer, between threads of one process, as plain values over channels, with no encoding at all (chunk
//!   data travels as shared, immutable snapshots);
//! - in multiplayer, over TCP, encoded (to come: docs/WORK_PACKAGES.md).
//!
//! The server and the client see the same `Link` either way, so singleplayer runs exactly the code multiplayer does.
//! The packet set is PrimeCraft's own, not b1.7.3's wire format: b1.7.3's packets are the reference for what state
//! has to cross, not for how it is encoded.

pub mod link;
pub mod local;
pub mod packet;

pub use link::{ClientLink, Link, LinkError, ServerLink, memory_pair};
pub use local::{LocalServer, ServerLauncher, ServerStatus, WorldSettings};
pub use packet::{ClientboundPacket, ServerboundPacket};

/// Bumped whenever a packet changes. A client and server of different versions refuse each other at hello.
pub const PROTOCOL_VERSION: i32 = 1;
