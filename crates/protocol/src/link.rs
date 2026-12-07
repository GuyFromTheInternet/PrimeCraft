//! One end of a connection, in memory or over TCP (Java: `net.minecraft.network.Connection`).
//!
//! Whoever owns a [`Link`] sends packets with [`Link::send`] and takes what arrived with [`Link::try_recv`] or
//! [`Link::drain`], on its own thread and without ever blocking. The two kinds differ only in how they are made:
//!
//! - [`memory_pair`]: two channels in one process. Packets cross as values; nothing is encoded or copied.
//! - [`crate::tcp`]: a socket, with a thread that reads and a thread that writes, as b1.7.3's `Connection` had. The
//!   writer encodes and coalesces what the owner queued; [`Link::flush`] tells it to write now.
//!
//! **Closing.** A link closes when its owner calls [`Link::close`] or drops it, when the other end goes, or (TCP) on a
//! time-out, an overflow or a bad frame. [`Link::close_reason`] then says why, as b1.7.3's `disconnect.*` keys or an
//! `Internal exception: ...`. What arrived before the close can still be taken: `try_recv` returns
//! [`LinkError::Closed`] only once it is all gone, as b1.7.3's `Connection.tick` handled its last packets before
//! `onDisconnect`.

use crate::codec::Encode;
use crate::packet::{ClientboundPacket, PacketInfo, ServerboundPacket};
use crate::tcp::TcpOut;
use crossbeam_channel::{Receiver, Sender, TryRecvError, unbounded};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum LinkError {
    #[error("the link is closed")]
    Closed,
}

/// b1.7.3's reasons for closing a connection, as language keys (`disconnect.*` in `lang/en_US.lang`).
pub mod reason {
    /// The other end hung up.
    pub const END_OF_STREAM: &str = "disconnect.endOfStream";
    /// Nothing arrived for too long.
    pub const TIMEOUT: &str = "disconnect.timeout";
    /// The other end did not read what was sent fast enough.
    pub const OVERFLOW: &str = "disconnect.overflow";
    /// This end closed it.
    pub const CLOSED: &str = "disconnect.closed";
}

/// What a link's owner and its threads share.
#[derive(Debug, Default)]
pub(crate) struct LinkState {
    closed: AtomicBool,
    /// Set by [`Link::close_after_flush`]: the reader stops, the writer writes what is queued and closes.
    pub(crate) quitting: AtomicBool,
    reason: Mutex<Option<String>>,
    /// Packets b1.7.3 would have sent through its slow queue that are not written yet (TCP) or not yet taken by the
    /// other end (memory).
    pub(crate) delayed: AtomicUsize,
    /// About how many bytes are queued and not yet written (TCP; b1.7.3's `estimatedRemaining`).
    pub(crate) backlog: AtomicUsize,
}

impl LinkState {
    /// Closes the link for `reason` unless it is closed already; true if this call closed it.
    pub(crate) fn close(&self, reason: &str) -> bool {
        let mut slot = self.reason.lock().unwrap_or_else(|e| e.into_inner());
        if self.closed.load(Ordering::Acquire) {
            return false;
        }
        *slot = Some(reason.to_owned());
        self.closed.store(true, Ordering::Release);
        true
    }

    pub(crate) fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }

    fn reason(&self) -> Option<String> {
        self.reason.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

/// How a link's packets leave.
pub(crate) enum Out<S> {
    /// Straight into the other end's channel. `peer` is the other end's state.
    Memory {
        tx: Sender<S>,
        peer: Arc<LinkState>,
    },
    Tcp(TcpOut<S>),
}

/// One end of a connection: sends `S`, receives `R`.
pub struct Link<S, R> {
    out: Out<S>,
    rx: Receiver<R>,
    state: Arc<LinkState>,
}

/// The client's end: sends serverbound packets, receives clientbound ones.
pub type ClientLink = Link<ServerboundPacket, ClientboundPacket>;
/// The server's end of one player's connection.
pub type ServerLink = Link<ClientboundPacket, ServerboundPacket>;

/// A connected pair of in-memory links, for a server in the same process.
pub fn memory_pair() -> (ClientLink, ServerLink) {
    let (to_server, from_client) = unbounded();
    let (to_client, from_server) = unbounded();
    let client = Arc::new(LinkState::default());
    let server = Arc::new(LinkState::default());
    (
        Link { out: Out::Memory { tx: to_server, peer: server.clone() }, rx: from_server, state: client.clone() },
        Link { out: Out::Memory { tx: to_client, peer: client }, rx: from_client, state: server },
    )
}

impl<S, R> Link<S, R> {
    pub(crate) fn from_parts(out: Out<S>, rx: Receiver<R>, state: Arc<LinkState>) -> Self {
        Link { out, rx, state }
    }

    fn peer(&self) -> Option<&LinkState> {
        match &self.out {
            Out::Memory { peer, .. } => Some(peer),
            Out::Tcp(_) => None,
        }
    }

    /// False once the link has closed, from either end.
    pub fn is_open(&self) -> bool {
        !self.state.is_closed()
            && !self.state.quitting.load(Ordering::Acquire)
            && !self.peer().is_some_and(LinkState::is_closed)
    }

    /// True once the link is closed for good: after [`Link::close_after_flush`], once the last packets are written.
    pub fn is_closed(&self) -> bool {
        self.state.is_closed() || self.peer().is_some_and(LinkState::is_closed)
    }

    /// Why the link closed, once it has.
    pub fn close_reason(&self) -> Option<String> {
        self.state.reason().or_else(|| self.peer().filter(|p| p.is_closed()).map(|_| reason::END_OF_STREAM.to_owned()))
    }

    /// Closes the link now, dropping whatever has not been written (`Connection.close`).
    pub fn close(&self, reason: &str) {
        if self.state.close(reason)
            && let Out::Tcp(out) = &self.out
        {
            out.shut_down();
        }
    }

    /// Writes everything queued, then closes, giving it at most two seconds (b1.7.3's `sendAndQuit`): the way to send
    /// a `Disconnect` and hang up. Nothing more is read.
    pub fn close_after_flush(&self) {
        match &self.out {
            Out::Memory { .. } => {
                self.state.close(reason::CLOSED);
            }
            Out::Tcp(out) => out.quit(&self.state),
        }
    }

    /// Hands what has been sent to the writer to write now, rather than when it next would on its own (TCP; the
    /// server calls this at the end of each tick). Does nothing in memory.
    pub fn flush(&self) {
        if let Out::Tcp(out) = &self.out {
            out.flush();
        }
    }

    /// How many packets b1.7.3 would have sent through its slower queue (`Packet.shouldDelay`) are still waiting to
    /// be written, or in memory to be taken by the other end (`Connection.countDelayedPackets`).
    pub fn delayed_count(&self) -> usize {
        self.state.delayed.load(Ordering::Acquire)
    }

    /// About how many bytes are queued and not yet written (TCP; b1.7.3's `estimatedRemaining`). 0 in memory.
    pub fn backlog(&self) -> usize {
        self.state.backlog.load(Ordering::Acquire)
    }

    /// The other end's address over TCP; `None` in memory.
    pub fn remote_address(&self) -> Option<SocketAddr> {
        match &self.out {
            Out::Memory { .. } => None,
            Out::Tcp(out) => Some(out.remote_address()),
        }
    }
}

impl<S: Encode + Send + 'static, R: PacketInfo> Link<S, R> {
    /// Queues a packet for the other end. Never blocks, never encodes: over TCP the writer thread does that. Fails once
    /// the link has closed; over TCP it closes the link itself if the other end lets more than b1.7.3's megabyte
    /// back up ([`reason::OVERFLOW`]).
    pub fn send(&self, packet: S) -> Result<(), LinkError> {
        if !self.is_open() {
            return Err(LinkError::Closed);
        }
        match &self.out {
            Out::Memory { tx, .. } => {
                let delayed = packet.is_delayed();
                if delayed {
                    self.state.delayed.fetch_add(1, Ordering::AcqRel);
                }
                tx.send(packet).map_err(|_| {
                    if delayed {
                        self.state.delayed.fetch_sub(1, Ordering::AcqRel);
                    }
                    LinkError::Closed
                })
            }
            Out::Tcp(out) => out.send(&self.state, packet),
        }
    }

    /// The next packet if one has arrived; `Ok(None)` if none has; `Err(Closed)` once the link has closed and
    /// everything that arrived before has been taken.
    pub fn try_recv(&self) -> Result<Option<R>, LinkError> {
        match self.rx.try_recv() {
            Ok(packet) => Ok(Some(self.took(packet))),
            Err(TryRecvError::Disconnected) => Err(LinkError::Closed),
            Err(TryRecvError::Empty) => {
                if self.is_open() {
                    return Ok(None);
                }
                // Whatever the other side sent before closing was queued before the close was seen: look once more.
                match self.rx.try_recv() {
                    Ok(packet) => Ok(Some(self.took(packet))),
                    Err(_) => Err(LinkError::Closed),
                }
            }
        }
    }

    /// Every packet that has arrived, in order. Stops at the first gap, and at the close.
    pub fn drain(&self) -> impl Iterator<Item = R> + '_ {
        std::iter::from_fn(|| self.try_recv().ok().flatten())
    }

    fn took(&self, packet: R) -> R {
        if let Some(peer) = self.peer()
            && packet.is_delayed()
        {
            peer.delayed.fetch_sub(1, Ordering::AcqRel);
        }
        packet
    }
}

impl<S, R> std::fmt::Debug for Link<S, R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Link")
            .field("remote", &self.remote_address())
            .field("open", &self.is_open())
            .field("reason", &self.close_reason())
            .field("delayed", &self.delayed_count())
            .finish()
    }
}

impl<S, R> Drop for Link<S, R> {
    /// Closes the link, unless [`Link::close_after_flush`] is still writing its last packets.
    fn drop(&mut self) {
        if !self.state.quitting.load(Ordering::Acquire) {
            self.close(reason::CLOSED);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunk_data::ChunkSnapshot;
    use pc_world::chunk::LevelChunk;

    #[test]
    fn packets_cross_and_close() {
        let (client, server) = memory_pair();
        client.send(ServerboundPacket::KeepAlive { id: 7 }).unwrap();
        assert_eq!(server.try_recv(), Ok(Some(ServerboundPacket::KeepAlive { id: 7 })));
        assert_eq!(server.try_recv(), Ok(None));
        drop(client);
        assert_eq!(server.try_recv(), Err(LinkError::Closed));
        assert!(!server.is_open());
        assert_eq!(server.close_reason().as_deref(), Some(reason::END_OF_STREAM));
    }

    #[test]
    fn what_was_sent_before_a_close_still_arrives() {
        let (client, server) = memory_pair();
        server.send(ClientboundPacket::Disconnect { reason: "bye".into() }).unwrap();
        server.close_after_flush();
        assert_eq!(server.send(ClientboundPacket::KeepAlive { id: 1 }), Err(LinkError::Closed));
        assert_eq!(client.try_recv(), Ok(Some(ClientboundPacket::Disconnect { reason: "bye".into() })));
        assert_eq!(client.try_recv(), Err(LinkError::Closed));
        assert_eq!(server.close_reason().as_deref(), Some(reason::CLOSED));
    }

    #[test]
    fn delayed_packets_count_until_taken() {
        let (client, server) = memory_pair();
        let chunk = Arc::new(ChunkSnapshot::capture(&LevelChunk::new(0, 0)));
        for _ in 0..3 {
            server.send(ClientboundPacket::ChunkData(chunk.clone())).unwrap();
        }
        server.send(ClientboundPacket::KeepAlive { id: 1 }).unwrap();
        assert_eq!(server.delayed_count(), 3);
        assert!(client.try_recv().unwrap().is_some());
        assert_eq!(server.delayed_count(), 2);
        assert_eq!(client.drain().count(), 3);
        assert_eq!(server.delayed_count(), 0);
    }
}
