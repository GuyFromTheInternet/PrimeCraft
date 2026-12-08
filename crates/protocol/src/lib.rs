//! `pc-protocol`: how a client and a server talk (Java: `net.minecraft.network` and `network.packet`).
//!
//! Packets are Rust enums ([`ClientboundPacket`], [`ServerboundPacket`]) covering everything b1.7.3's packets
//! carried, at full precision. A [`Link`] carries them:
//!
//! - in singleplayer, between threads of one process, as plain values over channels, with no encoding at all (chunk
//!   data travels as shared, immutable snapshots, [`chunk_data`]);
//! - in multiplayer, over TCP ([`tcp`]), in a compact binary form of PrimeCraft's own ([`codec`]).
//!
//! The server and the client see the same `Link` either way, so singleplayer runs exactly the code multiplayer does.
//! b1.7.3's packets are the reference for what state has to cross, not for how it is encoded.

pub mod chunk_data;
pub mod codec;
pub mod link;
pub mod local;
pub mod packet;
pub mod tcp;

pub use chunk_data::{BlockRegion, ChunkSnapshot};
pub use codec::{Decode, DecodeError, Encode};
pub use link::{ClientLink, Link, LinkError, ServerLink, memory_pair};
pub use local::{LocalServer, ServerLauncher, ServerStatus, WorldSettings};
pub use packet::{ClientboundPacket, PacketInfo, ServerboundPacket};
pub use tcp::TcpConfig;

/// The version of the packet set and its encoding, bumped whenever either changes. A client and a server of different
/// versions refuse each other at `Hello`, whose layout never changes ([`codec`]).
pub const PROTOCOL_VERSION: i32 = 2;

/// The port a server listens on unless told otherwise: b1.7.3's.
pub const DEFAULT_PORT: u16 = 25565;
