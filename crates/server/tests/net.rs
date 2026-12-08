//! The dedicated server's network end to end on localhost: logging in, the clock and keep-alives, leaving, and every
//! way a login can fail, with many clients at once and one that never reads.

use pc_protocol::codec::{WireWrite, encode_to_vec};
use pc_protocol::tcp::{self, TcpConfig};
use pc_protocol::{ClientLink, ClientboundPacket, LinkError, PROTOCOL_VERSION, ServerboundPacket, WorldSettings};
use pc_server::net::{AcceptorConfig, ConnectionAcceptor, LoginRequest, LoginVerdict};
use pc_server::stats::Stats;
use pc_server::{MinecraftServer, ServerOptions};
use pc_world::dimension::DimensionKind;
use pc_world::dimension::flat::FlatLayers;
use std::io::Write;
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Generous: other builds may be running on this machine.
const WAIT: Duration = Duration::from_secs(15);
const SEED: i64 = 8_675_309;

struct TestServer {
    address: SocketAddr,
    stop: Arc<AtomicBool>,
    stats: Arc<Stats>,
    thread: Option<JoinHandle<()>>,
    acceptor: ConnectionAcceptor,
}

impl TestServer {
    fn start(link: TcpConfig, configure: impl FnOnce(&mut MinecraftServer)) -> TestServer {
        let (incoming_tx, incoming) = crossbeam_channel::unbounded();
        let config = AcceptorConfig { link, throttle: Duration::from_secs(5) };
        let acceptor = ConnectionAcceptor::bind("127.0.0.1:0", config, incoming_tx).unwrap();
        let stats = Arc::new(Stats::default());
        let settings = WorldSettings {
            name: "net".into(),
            level_name: None,
            seed: SEED,
            username: String::new(),
            start_time: 1000,
        };
        // A flat world in memory: these tests are about the network, not the terrain.
        let options = ServerOptions {
            world_dir: None,
            overworld: DimensionKind::Flat(FlatLayers::parse("7,2*3,2").unwrap()),
            view_distance: 3,
            // b1.7.3's default is 20; these tests log in more at once.
            max_players: 64,
            ..ServerOptions::dedicated(settings, PathBuf::new())
        };
        let mut server = MinecraftServer::new(options, incoming, stats.clone()).unwrap();
        configure(&mut server);
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = stop.clone();
        let thread = std::thread::spawn(move || server.run(&thread_stop));
        TestServer { address: acceptor.local_addr(), stop, stats, thread: Some(thread), acceptor }
    }

    fn plain() -> TestServer {
        Self::start(TcpConfig::server(), |_| {})
    }

    fn connect(&self) -> ClientLink {
        tcp::connect(self.address).unwrap()
    }

    fn stop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            thread.join().unwrap();
        }
        self.acceptor.stop();
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        self.stop();
    }
}

/// The next packet, answering keep-alives on the way as a client does.
fn next(link: &ClientLink) -> Result<ClientboundPacket, LinkError> {
    let deadline = Instant::now() + WAIT;
    loop {
        match link.try_recv()? {
            Some(ClientboundPacket::KeepAlive { id }) => link.send(ServerboundPacket::KeepAlive { id })?,
            Some(p) => return Ok(p),
            None => {
                assert!(Instant::now() < deadline, "nothing arrived");
                std::thread::sleep(Duration::from_millis(2));
            }
        }
    }
}

/// The next time packet, past the spawn, the chunks, the inventory and whatever else a player is sent.
fn next_time(link: &ClientLink) -> ClientboundPacket {
    loop {
        let packet = next(link).unwrap();
        if let ClientboundPacket::SetTime { .. } = packet {
            return packet;
        }
    }
}

fn hello(link: &ClientLink, username: &str) {
    link.send(ServerboundPacket::Hello { protocol: PROTOCOL_VERSION, username: username.into() }).unwrap();
}

/// Logs in and returns the entity it was given.
fn log_in(link: &ClientLink, username: &str) -> i32 {
    hello(link, username);
    match next(link).unwrap() {
        ClientboundPacket::Welcome { entity, seed, dimension, level_time, .. } => {
            assert_eq!(seed, SEED);
            assert_eq!(dimension, 0);
            assert!(level_time >= 1000);
            entity.0
        }
        other => panic!("expected a welcome, got {other:?}"),
    }
}

fn refused(link: &ClientLink) -> String {
    match next(link) {
        Ok(ClientboundPacket::Disconnect { reason }) => {
            let deadline = Instant::now() + WAIT;
            while link.try_recv() != Err(LinkError::Closed) {
                assert!(Instant::now() < deadline, "the server kept the link open");
                std::thread::sleep(Duration::from_millis(2));
            }
            reason
        }
        other => panic!("expected a disconnect, got {other:?}"),
    }
}

#[test]
fn hello_welcome_time_keep_alive_and_goodbye() {
    let mut server = TestServer::plain();
    let client = server.connect();
    log_in(&client, "Alice");
    // The clock with the level's state after the welcome, then once a second.
    let time = match next_time(&client) {
        ClientboundPacket::SetTime { time, tick_time, day_time_speed, fixed_day_time } => {
            assert_eq!((tick_time, day_time_speed, fixed_day_time), (time, 1, None));
            time
        }
        other => panic!("expected the time, got {other:?}"),
    };
    // A keep-alive arrives within the second; answer it by hand this time.
    let deadline = Instant::now() + WAIT;
    let id = loop {
        match client.try_recv().unwrap() {
            Some(ClientboundPacket::KeepAlive { id }) => break id,
            Some(ClientboundPacket::SetTime { time: later, .. }) => assert!(later >= time),
            Some(_) => {}
            None => {
                assert!(Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(2));
            }
        }
    };
    client.send(ServerboundPacket::KeepAlive { id }).unwrap();
    match next_time(&client) {
        ClientboundPacket::SetTime { time: later, .. } => assert!(later >= time + 20),
        other => panic!("expected the time, got {other:?}"),
    }
    // Leave politely: the server sees the player go, and someone else can join.
    client.send(ServerboundPacket::Disconnect { reason: "Quitting".into() }).unwrap();
    client.close_after_flush();
    drop(client);
    let other = server.connect();
    log_in(&other, "Bob");
    // Stopping the server says so to whoever is still on.
    server.stop();
    loop {
        match next(&other) {
            Ok(ClientboundPacket::Disconnect { reason }) => {
                assert_eq!(reason, "Server closed");
                break;
            }
            Ok(_) => {}
            Err(e) => panic!("closed without a word: {e}"),
        }
    }
}

#[test]
fn versions_are_checked_both_ways() {
    let server = TestServer::plain();
    let newer = server.connect();
    newer.send(ServerboundPacket::Hello { protocol: PROTOCOL_VERSION + 1, username: "Alice".into() }).unwrap();
    assert_eq!(refused(&newer), "Outdated server!");
    let older = server.connect();
    older.send(ServerboundPacket::Hello { protocol: PROTOCOL_VERSION - 1, username: "Alice".into() }).unwrap();
    assert_eq!(refused(&older), "Outdated client!");
    // Written by hand, as any other version would: Hello's layout never changes.
    let mut raw = TcpStream::connect(server.address).unwrap();
    let mut payload = vec![1u8];
    payload.put_var_i32(1);
    payload.put_str("Old");
    let mut frame = Vec::new();
    frame.put_len(payload.len());
    frame.extend(payload);
    raw.write_all(&frame).unwrap();
    raw.set_read_timeout(Some(WAIT)).unwrap();
    let mut got = Vec::new();
    std::io::Read::read_to_end(&mut raw, &mut got).unwrap();
    let mut expected = Vec::new();
    let bye = encode_to_vec(&ClientboundPacket::Disconnect { reason: "Outdated client!".into() });
    expected.put_len(bye.len());
    expected.extend(bye);
    assert_eq!(got, expected);
}

#[test]
fn bad_names_are_refused() {
    let server = TestServer::plain();
    for name in ["", "a/b", " Steve"] {
        let client = server.connect();
        hello(&client, name);
        assert_eq!(refused(&client), "Invalid username!");
    }
}

#[test]
fn the_login_check_may_refuse() {
    let server = TestServer::start(TcpConfig::server(), |s| {
        s.set_login_check(Box::new(|r: &LoginRequest| {
            assert!(r.address.unwrap().ip().is_loopback());
            if r.username == "Mallory" {
                LoginVerdict::Refuse("You are banned from this server!".into())
            } else {
                LoginVerdict::Accept
            }
        }));
    });
    let mallory = server.connect();
    hello(&mallory, "Mallory");
    assert_eq!(refused(&mallory), "You are banned from this server!");
    let alice = server.connect();
    log_in(&alice, "Alice");
}

#[test]
fn leaving_during_the_login_harms_nothing() {
    let server = TestServer::plain();
    // Gone before a word.
    drop(TcpStream::connect(server.address).unwrap());
    // Gone in the middle of a frame.
    let mut raw = TcpStream::connect(server.address).unwrap();
    raw.write_all(&[20, 1, 4]).unwrap();
    drop(raw);
    // Gone with a hello still on its way, and a link dropped at once.
    let client = server.connect();
    hello(&client, "Ghost");
    drop(client);
    let alice = server.connect();
    log_in(&alice, "Alice");
}

#[test]
fn a_silent_connection_is_sent_away() {
    let server = TestServer::start(TcpConfig::server(), |s| s.set_login_timeout(10));
    let client = server.connect();
    let started = Instant::now();
    assert_eq!(refused(&client), "Took too long to log in");
    assert!(started.elapsed() >= Duration::from_millis(400));
}

#[test]
fn many_clients_at_once() {
    let server = TestServer::plain();
    let threads: Vec<_> = (0..40)
        .map(|i| {
            let address = server.address;
            std::thread::spawn(move || {
                let client = tcp::connect(address).unwrap();
                let entity = log_in(&client, &format!("Player{i}"));
                next_time(&client);
                next_time(&client);
                entity
            })
        })
        .collect();
    let mut entities: Vec<i32> = threads.into_iter().map(|t| t.join().unwrap()).collect();
    entities.sort_unstable();
    entities.dedup();
    assert_eq!(entities.len(), 40, "every player has an entity of its own");
}

/// A client that logs in and then never reads nor answers: it costs the server nothing, and goes when its link times
/// out. Everyone else plays on at full speed.
#[test]
fn a_client_that_stops_reading_stalls_nobody() {
    let link = TcpConfig { read_timeout: Duration::from_millis(2500), ..TcpConfig::server() };
    let server = TestServer::start(link, |_| {});
    let mut stuck = TcpStream::connect(server.address).unwrap();
    let hello = encode_to_vec(&ServerboundPacket::Hello { protocol: PROTOCOL_VERSION, username: "Stuck".into() });
    let mut frame = Vec::new();
    frame.put_len(hello.len());
    frame.extend(hello);
    stuck.write_all(&frame).unwrap();

    let alice = server.connect();
    log_in(&alice, "Alice");
    // Three seconds of play: the time keeps coming, a second apart.
    let started = Instant::now();
    let mut times = 0;
    while started.elapsed() < Duration::from_secs(3) {
        if let ClientboundPacket::SetTime { .. } = next(&alice).unwrap() {
            times += 1;
            // Something every second, as b1.7.3's client sent its position.
            alice.send(ServerboundPacket::KeepAlive { id: 0 }).unwrap();
        }
    }
    assert!(times >= 3, "only {times} time packets in 3 s");
    let status = server.stats.snapshot();
    assert!(status.tps > 15.0, "the server fell to {} TPS", status.tps);
    // The stuck client was timed out: its socket ends.
    stuck.set_read_timeout(Some(WAIT)).unwrap();
    let mut sink = Vec::new();
    let _ = std::io::Read::read_to_end(&mut stuck, &mut sink);
    // Alice is still on.
    next_time(&alice);
}

#[test]
fn loopback_is_never_throttled() {
    // b1.7.3 hung up on an address that came back within 5 s, except the machine's own.
    let server = TestServer::plain();
    for i in 0..5 {
        let client = server.connect();
        log_in(&client, &format!("Quick{i}"));
    }
}
