//! The TCP link: a socket with a reader thread and a writer thread (Java: `Connection`'s `readThread` and
//! `writeThread`, `NetworkWriterThread`, `CloseThread`).
//!
//! - The **owner** never touches the socket. [`crate::Link::send`] puts the packet on the writer's queue, after
//!   [`Encode::prepare`] has started any compression on the worker pool.
//! - The **writer** encodes what is queued into one buffer and writes it in one go: when the owner calls
//!   [`crate::Link::flush`] (the server does at the end of each tick), when [`TcpConfig::max_delay`] has passed since
//!   the oldest unwritten packet, or straight away when that is zero (the client). A writer stuck on a peer that does
//!   not read blocks only itself; the owner sees the backlog grow and closes the link past [`TcpConfig::max_backlog`].
//! - The **reader** cuts frames out of what arrives, decodes them and queues the packets for the owner, so decoding
//!   and decompressing chunk data happen off the owner's thread.
//!
//! **Time-outs, as b1.7.3's.** Nothing at all arriving for [`TcpConfig::read_timeout`] (its 30 s `SO_TIMEOUT`), or no
//! whole packet for [`TcpConfig::packet_timeout`] (its 1200 ticks of `noInputTicks`), closes the link with
//! `disconnect.timeout`. The server sends a keep-alive every second, so neither fires while the other end lives.

use crate::codec::{Decode, Encode, write_frame};
use crate::link::{ClientLink, Link, LinkError, LinkState, Out, ServerLink, reason};
use crossbeam_channel::{Receiver, RecvTimeoutError, SendTimeoutError, Sender, bounded, unbounded};
use std::io::{self, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::{Duration, Instant};

/// How often a blocked reader wakes to look at its clocks and at the link's state.
const POLL: Duration = Duration::from_millis(100);
/// The writer writes once this much is buffered, flush or not.
const WRITE_AT: usize = 64 << 10;

/// The settings of a TCP link. [`TcpConfig::server`] and [`TcpConfig::client`] are b1.7.3's.
#[derive(Clone, Debug)]
pub struct TcpConfig {
    /// Close with `disconnect.timeout` if not a byte arrives for this long (b1.7.3: `setSoTimeout(30000)`).
    pub read_timeout: Duration,
    /// Close with `disconnect.timeout` if no whole packet arrives for this long (b1.7.3: `noInputTicks == 1200`).
    pub packet_timeout: Duration,
    /// Close if a write cannot finish for this long. b1.7.3 had none; the backlog caught such peers instead.
    pub write_timeout: Duration,
    /// Close with `disconnect.overflow` once this many bytes (estimated) wait to be written (b1.7.3: 1048576).
    pub max_backlog: usize,
    /// The longest a packet waits in the writer's buffer for a flush. Zero writes as soon as the queue is empty.
    pub max_delay: Duration,
    /// How long [`crate::Link::close_after_flush`] lets the writer try (b1.7.3's `CloseThread`: 2 s).
    pub close_grace: Duration,
    /// How many decoded packets may wait for the owner before the reader stops reading; `None` for no limit.
    pub inbound_capacity: Option<usize>,
}

impl TcpConfig {
    /// A server's end of a player's connection.
    pub fn server() -> Self {
        TcpConfig {
            read_timeout: Duration::from_secs(30),
            packet_timeout: Duration::from_secs(60),
            write_timeout: Duration::from_secs(30),
            max_backlog: 1 << 20,
            // One tick: the server flushes at the end of each, this only catches a missed one.
            max_delay: Duration::from_millis(50),
            close_grace: Duration::from_secs(2),
            // A client sends a few packets a tick; this many waiting means it floods, and then it waits.
            inbound_capacity: Some(4096),
        }
    }

    /// A client's connection to a server.
    pub fn client() -> Self {
        TcpConfig { max_delay: Duration::ZERO, inbound_capacity: None, ..TcpConfig::server() }
    }
}

/// Connects to a server, with b1.7.3's settings for a client.
pub fn connect(address: impl ToSocketAddrs) -> io::Result<ClientLink> {
    connect_with(address, &TcpConfig::client())
}

/// Connects to a server. Each address `address` resolves to is tried in turn, each for at most the read time-out.
pub fn connect_with(address: impl ToSocketAddrs, config: &TcpConfig) -> io::Result<ClientLink> {
    let mut last = io::Error::new(io::ErrorKind::InvalidInput, "the address resolved to nothing");
    for addr in address.to_socket_addrs()? {
        match TcpStream::connect_timeout(&addr, config.read_timeout) {
            Ok(stream) => return open(stream, config, "Client"),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// Makes the server's link of an accepted socket.
pub fn accept_link(stream: TcpStream, config: &TcpConfig) -> io::Result<ServerLink> {
    open(stream, config, "Server")
}

/// Starts a link's threads on a connected socket.
pub fn open<S, R>(stream: TcpStream, config: &TcpConfig, side: &str) -> io::Result<Link<S, R>>
where
    S: Encode + Send + 'static,
    R: Decode + Send + 'static,
{
    stream.set_nodelay(true)?;
    stream.set_read_timeout(Some(POLL))?;
    stream.set_write_timeout(Some(config.write_timeout))?;
    let address = stream.peer_addr()?;
    let stream = Arc::new(stream);
    let state = Arc::new(LinkState::default());
    let (out_tx, out_rx) = unbounded();
    let (in_tx, in_rx) = match config.inbound_capacity {
        Some(n) => bounded(n),
        None => unbounded(),
    };

    let reader = Reader { stream: stream.clone(), state: state.clone(), tx: in_tx, config: config.clone() };
    thread::Builder::new().name(format!("{side} read thread")).spawn(move || reader.run())?;
    let writer = Writer::<S> {
        stream: stream.clone(),
        state: state.clone(),
        rx: out_rx,
        config: config.clone(),
        buf: Vec::with_capacity(WRITE_AT),
        scratch: Vec::new(),
        estimate: 0,
        delayed: 0,
    };
    let writer = thread::Builder::new().name(format!("{side} write thread")).spawn(move || writer.run());
    if let Err(e) = writer {
        state.close(reason::CLOSED);
        let _ = stream.shutdown(Shutdown::Both);
        return Err(e);
    }

    let out = TcpOut { tx: out_tx, stream, address, max_backlog: config.max_backlog, close_grace: config.close_grace };
    Ok(Link::from_parts(Out::Tcp(out), in_rx, state))
}

enum ToWriter<S> {
    /// A packet and its estimated size.
    Packet(S, usize),
    Flush,
    /// Write what is queued, then close.
    Quit,
}

/// The owner's side of a TCP link.
pub(crate) struct TcpOut<S> {
    tx: Sender<ToWriter<S>>,
    stream: Arc<TcpStream>,
    address: SocketAddr,
    max_backlog: usize,
    close_grace: Duration,
}

impl<S: Encode> TcpOut<S> {
    pub(crate) fn send(&self, state: &LinkState, packet: S) -> Result<(), LinkError> {
        let size = packet.estimated_size();
        // b1.7.3 checked this at its tick; checked here, the link closes at the same packet or sooner.
        if state.backlog.fetch_add(size, Ordering::AcqRel) + size > self.max_backlog {
            if state.close(reason::OVERFLOW) {
                self.shut_down();
            }
            return Err(LinkError::Closed);
        }
        if packet.is_delayed() {
            state.delayed.fetch_add(1, Ordering::AcqRel);
        }
        packet.prepare();
        self.tx.send(ToWriter::Packet(packet, size)).map_err(|_| LinkError::Closed)
    }
}

impl<S> TcpOut<S> {
    pub(crate) fn flush(&self) {
        let _ = self.tx.send(ToWriter::Flush);
    }

    pub(crate) fn quit(&self, state: &Arc<LinkState>) {
        if state.is_closed() || state.quitting.swap(true, Ordering::AcqRel) {
            return;
        }
        let _ = self.tx.send(ToWriter::Quit);
        // b1.7.3's CloseThread: if the writer is not done in time, close anyway.
        let (timer_state, stream, grace) = (state.clone(), self.stream.clone(), self.close_grace);
        let spawned = thread::Builder::new().name("Close thread".into()).spawn(move || {
            thread::sleep(grace);
            if timer_state.close(reason::CLOSED) {
                let _ = stream.shutdown(Shutdown::Both);
            }
        });
        if spawned.is_err() && state.close(reason::CLOSED) {
            self.shut_down();
        }
    }

    pub(crate) fn shut_down(&self) {
        let _ = self.stream.shutdown(Shutdown::Both);
    }

    pub(crate) fn remote_address(&self) -> SocketAddr {
        self.address
    }
}

/// Closes a link from one of its threads.
fn fail(state: &LinkState, stream: &TcpStream, why: &str) {
    if state.close(why) {
        tracing::debug!(peer = ?stream.peer_addr().ok(), reason = why, "connection closed");
        let _ = stream.shutdown(Shutdown::Both);
    }
}

fn internal(e: impl std::fmt::Display) -> String {
    format!("Internal exception: {e}")
}

struct Writer<S> {
    stream: Arc<TcpStream>,
    state: Arc<LinkState>,
    rx: Receiver<ToWriter<S>>,
    config: TcpConfig,
    /// Frames encoded and not yet written.
    buf: Vec<u8>,
    scratch: Vec<u8>,
    /// The estimated sizes and the delayed packets in `buf`, given back to the link's counts once written.
    estimate: usize,
    delayed: usize,
}

impl<S: Encode> Writer<S> {
    fn run(mut self) {
        let mut oldest: Option<Instant> = None;
        loop {
            let mut flush = false;
            let mut quit = false;
            let first = match oldest {
                Some(t) => self.rx.recv_deadline(t + self.config.max_delay),
                None => self.rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match first {
                Ok(msg) => self.take(msg, &mut flush, &mut quit),
                Err(RecvTimeoutError::Timeout) => flush = true,
                // The owner dropped the link, which closed it.
                Err(RecvTimeoutError::Disconnected) => return,
            }
            while let Ok(msg) = self.rx.try_recv() {
                self.take(msg, &mut flush, &mut quit);
            }
            if self.state.is_closed() {
                return;
            }
            if oldest.is_none() && !self.buf.is_empty() {
                oldest = Some(Instant::now());
            }
            if flush || quit || self.config.max_delay.is_zero() || self.buf.len() >= WRITE_AT {
                if let Err(e) = self.write() {
                    let why = match e.kind() {
                        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => reason::TIMEOUT.to_owned(),
                        _ => internal(e),
                    };
                    fail(&self.state, &self.stream, &why);
                    return;
                }
                oldest = None;
            }
            if quit {
                fail(&self.state, &self.stream, reason::CLOSED);
                return;
            }
        }
    }

    fn take(&mut self, msg: ToWriter<S>, flush: &mut bool, quit: &mut bool) {
        match msg {
            ToWriter::Packet(packet, size) => {
                write_frame(&packet, &mut self.scratch, &mut self.buf);
                self.estimate += size;
                self.delayed += usize::from(packet.is_delayed());
            }
            ToWriter::Flush => *flush = true,
            ToWriter::Quit => *quit = true,
        }
    }

    fn write(&mut self) -> io::Result<()> {
        if self.buf.is_empty() {
            return Ok(());
        }
        (&*self.stream).write_all(&self.buf)?;
        self.buf.clear();
        if self.buf.capacity() > 4 * WRITE_AT {
            self.buf.shrink_to(WRITE_AT);
        }
        self.state.backlog.fetch_sub(std::mem::take(&mut self.estimate), Ordering::AcqRel);
        self.state.delayed.fetch_sub(std::mem::take(&mut self.delayed), Ordering::AcqRel);
        Ok(())
    }
}

struct Reader<R> {
    stream: Arc<TcpStream>,
    state: Arc<LinkState>,
    tx: Sender<R>,
    config: TcpConfig,
}

impl<R: Decode> Reader<R> {
    fn run(self) {
        let mut buf: Vec<u8> = Vec::with_capacity(16 << 10);
        let mut start = 0;
        let mut last_byte = Instant::now();
        let mut last_packet = Instant::now();
        loop {
            if self.stopped() {
                return;
            }
            // Every whole frame that has arrived.
            loop {
                let (header, len) = match frame_header(&buf[start..], R::MAX_FRAME) {
                    Ok(Some(frame)) => frame,
                    Ok(None) => break,
                    Err(e) => return fail(&self.state, &self.stream, &internal(e)),
                };
                let payload = &buf[start + header..start + header + len];
                start += header + len;
                match R::decode(payload) {
                    Ok(packet) => {
                        last_packet = Instant::now();
                        if !self.deliver(packet) {
                            return;
                        }
                    }
                    Err(e) => return fail(&self.state, &self.stream, &internal(e)),
                }
            }
            buf.drain(..start);
            start = 0;

            let filled = buf.len();
            buf.resize(filled + (16 << 10), 0);
            let read = (&*self.stream).read(&mut buf[filled..]);
            buf.truncate(filled + *read.as_ref().unwrap_or(&0));
            match read {
                Ok(0) => {
                    if !self.stopped() {
                        fail(&self.state, &self.stream, reason::END_OF_STREAM);
                    }
                    return;
                }
                Ok(_) => last_byte = Instant::now(),
                Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => {}
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => {
                    if !self.stopped() {
                        fail(&self.state, &self.stream, &internal(e));
                    }
                    return;
                }
            }
            if last_byte.elapsed() >= self.config.read_timeout || last_packet.elapsed() >= self.config.packet_timeout {
                return fail(&self.state, &self.stream, reason::TIMEOUT);
            }
        }
    }

    fn stopped(&self) -> bool {
        self.state.is_closed() || self.state.quitting.load(Ordering::Acquire)
    }

    /// Hands a packet to the owner, waiting while its queue is full. False once the link is done.
    fn deliver(&self, mut packet: R) -> bool {
        loop {
            match self.tx.send_timeout(packet, POLL) {
                Ok(()) => return true,
                Err(SendTimeoutError::Disconnected(_)) => return false,
                Err(SendTimeoutError::Timeout(p)) => {
                    if self.stopped() {
                        return false;
                    }
                    packet = p;
                }
            }
        }
    }
}

/// A frame's header if a whole frame has arrived: the header's length and the payload's. A frame's length is a varint
/// of at most four bytes, which `max` keeps well inside.
fn frame_header(buf: &[u8], max: usize) -> Result<Option<(usize, usize)>, crate::codec::DecodeError> {
    let mut len = 0usize;
    for (i, &b) in buf.iter().take(4).enumerate() {
        len |= ((b & 0x7F) as usize) << (7 * i);
        if b & 0x80 == 0 {
            if len > max {
                return Err(crate::codec::DecodeError::TooLong { len: len as u64, max });
            }
            return Ok((buf.len() - (i + 1) >= len).then_some((i + 1, len)));
        }
    }
    if buf.len() >= 4 {
        return Err(crate::codec::DecodeError::Invalid("a frame length over four bytes"));
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::WireWrite;

    #[test]
    fn frame_headers() {
        assert_eq!(frame_header(&[], 100), Ok(None));
        assert_eq!(frame_header(&[3, 1, 2], 100), Ok(None));
        assert_eq!(frame_header(&[3, 1, 2, 3, 9], 100), Ok(Some((1, 3))));
        let mut big = Vec::new();
        big.put_len(300);
        assert_eq!(frame_header(&big, 100), Err(crate::codec::DecodeError::TooLong { len: 300, max: 100 }));
        big.resize(2 + 300, 0);
        assert_eq!(frame_header(&big, 1000), Ok(Some((2, 300))));
        assert!(frame_header(&[0x80, 0x80, 0x80, 0x80, 0], usize::MAX).is_err());
        assert_eq!(frame_header(&[0x80, 0x80], 100), Ok(None));
    }
}
