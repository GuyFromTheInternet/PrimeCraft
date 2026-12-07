use crate::packet::{ClientboundPacket, ServerboundPacket};
use crossbeam_channel::{Receiver, Sender, TryRecvError, unbounded};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum LinkError {
    #[error("the other side closed the link")]
    Closed,
}

/// One end of a connection: sends `S`, receives `R`.
///
/// The in-memory link is a pair of channels; sending never blocks and never encodes. The TCP link (to come) will be
/// another way of making a `Link`, so nothing that uses one changes.
#[derive(Debug)]
pub struct Link<S, R> {
    tx: Sender<S>,
    rx: Receiver<R>,
    /// Cleared when this end is dropped.
    mine: Arc<AtomicBool>,
    /// The other end's flag.
    peer: Arc<AtomicBool>,
}

/// The client's end: sends serverbound packets, receives clientbound ones.
pub type ClientLink = Link<ServerboundPacket, ClientboundPacket>;
/// The server's end of one player's connection.
pub type ServerLink = Link<ClientboundPacket, ServerboundPacket>;

/// A connected pair of in-memory links, for a server in the same process.
pub fn memory_pair() -> (ClientLink, ServerLink) {
    let (to_server, from_client) = unbounded();
    let (to_client, from_server) = unbounded();
    let client_alive = Arc::new(AtomicBool::new(true));
    let server_alive = Arc::new(AtomicBool::new(true));
    (
        Link { tx: to_server, rx: from_server, mine: client_alive.clone(), peer: server_alive.clone() },
        Link { tx: to_client, rx: from_client, mine: server_alive, peer: client_alive },
    )
}

impl<S, R> Link<S, R> {
    pub fn send(&self, packet: S) -> Result<(), LinkError> {
        self.tx.send(packet).map_err(|_| LinkError::Closed)
    }

    /// The next packet if one has arrived; `Ok(None)` if none has; `Err(Closed)` once the other side is gone and
    /// everything it sent has been read.
    pub fn try_recv(&self) -> Result<Option<R>, LinkError> {
        match self.rx.try_recv() {
            Ok(packet) => Ok(Some(packet)),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => Err(LinkError::Closed),
        }
    }

    /// Every packet that has arrived, in order.
    pub fn drain(&self) -> impl Iterator<Item = R> + '_ {
        self.rx.try_iter()
    }

    /// False once the other side has dropped its end.
    pub fn is_open(&self) -> bool {
        self.peer.load(Ordering::Acquire)
    }
}

impl<S, R> Drop for Link<S, R> {
    fn drop(&mut self) {
        self.mine.store(false, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packets_cross_and_close() {
        let (client, server) = memory_pair();
        client.send(ServerboundPacket::KeepAlive { id: 7 }).unwrap();
        assert_eq!(server.try_recv(), Ok(Some(ServerboundPacket::KeepAlive { id: 7 })));
        assert_eq!(server.try_recv(), Ok(None));
        drop(client);
        assert_eq!(server.try_recv(), Err(LinkError::Closed));
        assert!(!server.is_open());
    }
}
