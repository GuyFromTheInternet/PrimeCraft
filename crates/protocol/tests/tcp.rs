//! The TCP link on localhost: packets cross in order, writes wait for a flush, and every way a link can end ends it
//! with b1.7.3's reason, without blocking the side that owns it.

mod common;

use common::{CLIENTBOUND_KINDS, Rng, SERVERBOUND_KINDS, clientbound, serverbound};
use pc_protocol::codec::{WireWrite, encode_to_vec};
use pc_protocol::link::reason;
use pc_protocol::tcp::{self, TcpConfig};
use pc_protocol::{ClientLink, ClientboundPacket, Link, LinkError, PacketInfo, ServerLink, ServerboundPacket};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Generous: other builds may be running on this machine.
const WAIT: Duration = Duration::from_secs(10);

fn pair(server: &TcpConfig, client: &TcpConfig) -> (ClientLink, ServerLink) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let client = tcp::connect_with(listener.local_addr().unwrap(), client).unwrap();
    let (stream, _) = listener.accept().unwrap();
    (client, tcp::accept_link(stream, server).unwrap())
}

/// A link to a raw socket that the test drives by hand.
fn raw_pair(server: &TcpConfig) -> (TcpStream, ServerLink) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let raw = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (stream, _) = listener.accept().unwrap();
    (raw, tcp::accept_link(stream, server).unwrap())
}

fn recv<S, R>(link: &Link<S, R>) -> Result<R, LinkError>
where
    S: pc_protocol::Encode + Send + 'static,
    R: PacketInfo + std::fmt::Debug,
{
    let deadline = Instant::now() + WAIT;
    loop {
        if let Some(p) = link.try_recv()? {
            return Ok(p);
        }
        assert!(Instant::now() < deadline, "nothing arrived");
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn closed_reason<S, R>(link: &Link<S, R>) -> String
where
    S: pc_protocol::Encode + Send + 'static,
    R: PacketInfo + std::fmt::Debug,
{
    let deadline = Instant::now() + WAIT;
    loop {
        match link.try_recv() {
            Err(LinkError::Closed) => return link.close_reason().expect("a closed link says why"),
            Ok(_) => {}
        }
        assert!(Instant::now() < deadline, "the link stayed open");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn frame(payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.put_len(payload.len());
    out.extend_from_slice(payload);
    out
}

#[test]
fn every_packet_crosses_in_order() {
    let (client, server) = pair(&TcpConfig::server(), &TcpConfig::client());
    let mut rng = Rng::new(42);
    let down: Vec<ClientboundPacket> = (0..400).map(|i| clientbound(&mut rng, i % CLIENTBOUND_KINDS)).collect();
    let up: Vec<ServerboundPacket> = (0..400).map(|i| serverbound(&mut rng, i % SERVERBOUND_KINDS)).collect();
    for (i, p) in down.iter().enumerate() {
        server.send(p.clone()).unwrap();
        if i % 37 == 0 {
            server.flush();
        }
    }
    server.flush();
    for p in &up {
        client.send(p.clone()).unwrap();
    }
    for p in &down {
        assert_eq!(&recv(&client).unwrap(), p);
    }
    for p in &up {
        assert_eq!(&recv(&server).unwrap(), p);
    }
    assert!(client.remote_address().unwrap().ip().is_loopback());
    assert!(server.remote_address().unwrap().ip().is_loopback());
}

#[test]
fn a_server_link_writes_at_the_flush() {
    let config = TcpConfig { max_delay: Duration::from_secs(60), ..TcpConfig::server() };
    let (client, server) = pair(&config, &TcpConfig::client());
    server.send(ClientboundPacket::KeepAlive { id: 1 }).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(client.try_recv(), Ok(None), "written before the flush");
    assert!(server.backlog() > 0);
    server.flush();
    assert_eq!(recv(&client), Ok(ClientboundPacket::KeepAlive { id: 1 }));
    // A packet that waits longer than the delay goes on its own.
    let config = TcpConfig { max_delay: Duration::from_millis(100), ..TcpConfig::server() };
    let (client, server) = pair(&config, &TcpConfig::client());
    server.send(ClientboundPacket::KeepAlive { id: 2 }).unwrap();
    assert_eq!(recv(&client), Ok(ClientboundPacket::KeepAlive { id: 2 }));
    let deadline = Instant::now() + WAIT;
    while server.backlog() > 0 {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn delayed_packets_are_counted_until_written() {
    let config = TcpConfig { max_delay: Duration::from_secs(60), ..TcpConfig::server() };
    let (client, server) = pair(&config, &TcpConfig::client());
    let chunk = Arc::new(Rng::new(1).chunk());
    for _ in 0..3 {
        server.send(ClientboundPacket::ChunkData(chunk.clone())).unwrap();
    }
    server.send(ClientboundPacket::KeepAlive { id: 1 }).unwrap();
    assert_eq!(server.delayed_count(), 3);
    server.flush();
    for _ in 0..3 {
        assert!(matches!(recv(&client), Ok(ClientboundPacket::ChunkData(c)) if *c == *chunk));
    }
    assert_eq!(recv(&client), Ok(ClientboundPacket::KeepAlive { id: 1 }));
    assert_eq!(server.delayed_count(), 0);
}

#[test]
fn close_after_flush_sends_the_last_packets_first() {
    let config = TcpConfig { max_delay: Duration::from_secs(60), ..TcpConfig::server() };
    let (client, server) = pair(&config, &TcpConfig::client());
    for id in 0..100 {
        server.send(ClientboundPacket::KeepAlive { id }).unwrap();
    }
    server.send(ClientboundPacket::Disconnect { reason: "Kicked".into() }).unwrap();
    server.close_after_flush();
    assert_eq!(server.send(ClientboundPacket::KeepAlive { id: 0 }), Err(LinkError::Closed));
    drop(server);
    for id in 0..100 {
        assert_eq!(recv(&client), Ok(ClientboundPacket::KeepAlive { id }));
    }
    assert_eq!(recv(&client), Ok(ClientboundPacket::Disconnect { reason: "Kicked".into() }));
    assert_eq!(closed_reason(&client), reason::END_OF_STREAM);
}

#[test]
fn a_hang_up_is_the_end_of_the_stream() {
    let (raw, server) = raw_pair(&TcpConfig::server());
    drop(raw);
    assert_eq!(closed_reason(&server), reason::END_OF_STREAM);
    assert_eq!(server.send(ClientboundPacket::KeepAlive { id: 1 }), Err(LinkError::Closed));
}

#[test]
fn silence_times_out() {
    let config = TcpConfig { read_timeout: Duration::from_millis(300), ..TcpConfig::server() };
    let (_raw, server) = raw_pair(&config);
    let started = Instant::now();
    assert_eq!(closed_reason(&server), reason::TIMEOUT);
    assert!(started.elapsed() >= Duration::from_millis(300));
}

#[test]
fn bytes_without_a_whole_packet_time_out() {
    let config = TcpConfig {
        read_timeout: Duration::from_millis(400),
        packet_timeout: Duration::from_millis(800),
        ..TcpConfig::server()
    };
    let (mut raw, server) = raw_pair(&config);
    // A frame of 100 bytes, a byte at a time, too slowly to finish.
    raw.write_all(&[100]).unwrap();
    let started = Instant::now();
    let dripping = std::thread::spawn(move || {
        for _ in 0..40 {
            std::thread::sleep(Duration::from_millis(100));
            if raw.write_all(&[0]).is_err() {
                break;
            }
        }
    });
    assert_eq!(closed_reason(&server), reason::TIMEOUT);
    assert!(started.elapsed() >= Duration::from_millis(700), "the read time-out fired, not the packet one");
    dripping.join().unwrap();
}

#[test]
fn a_bad_frame_is_an_internal_exception() {
    let (mut raw, server) = raw_pair(&TcpConfig::server());
    raw.write_all(&frame(&[0xEE])).unwrap();
    assert_eq!(closed_reason(&server), "Internal exception: Bad packet id 238");

    let (mut raw, server) = raw_pair(&TcpConfig::server());
    let mut huge = Vec::new();
    huge.put_len(1 << 20);
    raw.write_all(&huge).unwrap();
    let why = closed_reason(&server);
    assert!(why.starts_with("Internal exception: Received length longer than maximum allowed"), "{why}");

    // A good packet first still arrives.
    let (mut raw, server) = raw_pair(&TcpConfig::server());
    let hello = encode_to_vec(&ServerboundPacket::KeepAlive { id: 5 });
    raw.write_all(&[frame(&hello), frame(&[0x01, 0xFF])].concat()).unwrap();
    assert_eq!(recv(&server), Ok(ServerboundPacket::KeepAlive { id: 5 }));
    assert!(closed_reason(&server).starts_with("Internal exception"));
}

#[test]
fn frames_split_anywhere_still_arrive() {
    let (mut raw, server) = raw_pair(&TcpConfig::server());
    let mut rng = Rng::new(17);
    let packets: Vec<ServerboundPacket> = (0..200).map(|i| serverbound(&mut rng, i % SERVERBOUND_KINDS)).collect();
    let bytes: Vec<u8> = packets.iter().flat_map(|p| frame(&encode_to_vec(p))).collect();
    let mut at = 0;
    while at < bytes.len() {
        let n = (1 + rng.below(50)).min(bytes.len() - at);
        raw.write_all(&bytes[at..at + n]).unwrap();
        raw.flush().unwrap();
        at += n;
        if rng.one_in(10) {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    for p in &packets {
        assert_eq!(&recv(&server).unwrap(), p);
    }
}

/// A client that stops reading: the server's sends never block, and once a megabyte waits the link closes with
/// b1.7.3's `disconnect.overflow`.
#[test]
fn a_peer_that_does_not_read_overflows_without_blocking() {
    let (raw, server) = raw_pair(&TcpConfig::server());
    // Random chunks barely compress: about 80 KB each on the wire.
    let chunk = Arc::new(Rng::new(9).chunk());
    let mut slowest = Duration::ZERO;
    let started = Instant::now();
    let mut sent = 0usize;
    loop {
        let t = Instant::now();
        let result = server.send(ClientboundPacket::ChunkData(chunk.clone()));
        server.flush();
        slowest = slowest.max(t.elapsed());
        if result.is_err() {
            break;
        }
        sent += 1;
        assert!(started.elapsed() < WAIT * 3, "never overflowed after {sent} chunks");
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(server.close_reason().as_deref(), Some(reason::OVERFLOW));
    assert!(slowest < Duration::from_millis(100), "a send took {slowest:?}");
    assert!(sent > 3, "overflowed after only {sent}");
    drop(raw);
}

#[test]
fn closing_a_link_ends_both_threads_and_the_other_side() {
    let (client, server) = pair(&TcpConfig::server(), &TcpConfig::client());
    server.close("Kicked by an operator");
    assert_eq!(server.close_reason().as_deref(), Some("Kicked by an operator"));
    assert!(!server.is_open());
    assert_eq!(closed_reason(&client), reason::END_OF_STREAM);
    // Reading a closed raw socket ends: the server's threads hung up.
    let (mut raw, server) = raw_pair(&TcpConfig::server());
    drop(server);
    raw.set_read_timeout(Some(WAIT)).unwrap();
    let mut buf = [0u8; 16];
    assert!(matches!(raw.read(&mut buf), Ok(0) | Err(_)));
}
