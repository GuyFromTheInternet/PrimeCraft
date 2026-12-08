//! The binary encoding for TCP (Java: each packet's `read` and `write`, and `Packet.readPacket` / `writePacket`).
//!
//! A packet is a **frame**: a varint length, then the payload, a byte for the packet's id and its fields
//! ([`wire`]). The ids are b1.7.3's where one packet stands for one b1.7.3 packet, and new ones (56, 57, 72, 140-142)
//! where PrimeCraft splits or adds one.
//!
//! **Versions.** [`crate::PROTOCOL_VERSION`] names this encoding. Two layouts never change, so that any two versions
//! can talk long enough to refuse each other: `Hello` (serverbound 1: varint protocol, string name) and `Disconnect`
//! (255 both ways: a string).
//!
//! **Chunk data** crosses deflated ([`crate::chunk_data`]). The bytes come from the snapshot, which compresses itself
//! once; [`Encode::prepare`] starts that on the worker pool as soon as a TCP link is given the packet, so the link's
//! writer thread usually finds it done. The tick thread never compresses.

mod clientbound;
mod serverbound;
pub mod wire;

use crate::packet::PacketInfo;
pub use wire::{Reader, WireWrite};

/// The largest frame a client accepts: a chunk deflated is well under this, and its sections raw are 80 KB.
pub const MAX_CLIENTBOUND_FRAME: usize = 2 << 20;
/// The largest frame a server accepts. b1.7.3's longest serverbound packet was a sign, about 140 bytes.
pub const MAX_SERVERBOUND_FRAME: usize = 32 << 10;

/// Why a frame could not be read.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum DecodeError {
    #[error("the packet ended early")]
    Truncated,
    #[error("Bad packet id {0}")]
    UnknownPacket(u8),
    #[error("{0}")]
    Invalid(&'static str),
    #[error("Received length longer than maximum allowed ({len} > {max})")]
    TooLong { len: u64, max: usize },
    #[error("{0} bytes after the end of the packet")]
    TrailingBytes(usize),
    #[error("bad NBT: {0}")]
    Nbt(String),
}

/// A packet that can be written for TCP.
pub trait Encode: PacketInfo {
    /// Writes the payload: the id and the fields.
    fn encode(&self, out: &mut Vec<u8>);

    /// Called on the sender's thread when a TCP link is handed the packet, before it is queued: the place to start
    /// slow work on workers (compressing chunk data) so that it is done by the time the writer gets to it.
    fn prepare(&self) {}
}

/// A packet that can be read from TCP.
pub trait Decode: Sized + PacketInfo {
    /// The largest frame this side accepts.
    const MAX_FRAME: usize;

    /// Reads a payload: the id and the fields, and nothing after.
    fn decode(payload: &[u8]) -> Result<Self, DecodeError>;
}

/// Appends one frame: the payload's length, then the payload.
pub fn write_frame<P: Encode>(packet: &P, scratch: &mut Vec<u8>, out: &mut Vec<u8>) {
    scratch.clear();
    packet.encode(scratch);
    out.put_len(scratch.len());
    out.extend_from_slice(scratch);
}

/// One packet's payload, as a test or a measurement wants it.
pub fn encode_to_vec<P: Encode>(packet: &P) -> Vec<u8> {
    let mut out = Vec::new();
    packet.encode(&mut out);
    out
}

/// The bytes a packet takes on the wire, its frame's length prefix included.
pub fn framed_len<P: Encode>(packet: &P) -> usize {
    let payload = encode_to_vec(packet).len();
    let mut prefix = Vec::new();
    prefix.put_len(payload);
    prefix.len() + payload
}
