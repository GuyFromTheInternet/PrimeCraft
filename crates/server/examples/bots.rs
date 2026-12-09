//! The bot load test of RESEARCH.md §8: a dedicated server in this process, with headless bots that log in over TCP,
//! walk at walking speed, dig and place.
//!
//!     cargo run --release -p pc-server --example bots -- [--bots 100] [--warmup 30] [--seconds 60] [--view 10]
//!
//! - **The server** is a dedicated one on a new world (seed 42) in `target/bots-world`, with b1.7.3's rules except
//!   `allow-flight` (a bot walking off a ledge drops a tick late) and no connection throttle (every bot comes from
//!   127.0.0.1). This program runs its tick loop, as `MinecraftServer::run` does, to time every tick.
//! - **Each bot** has its own thread and link. It logs in, answers the server's teleports and keep-alives, respawns when
//!   it dies, and walks at 4.3 m/s in a heading it changes now and then, so the bots spread out over the world and keep
//!   asking for new chunks. It finds the ground from the chunks it is sent (one copy of the heights for all the bots),
//!   climbs a block at a time, and turns away from walls, trees and drops of more than three blocks. Once it is past
//!   the spawn's protection, every 5 s or so it digs the block ahead of its feet by hand, which takes dirt or grass 11
//!   ticks, and puts a block of dirt back (each bot is given 64).
//!
//! It prints, for the measured seconds after the warm-up:
//! - ticks a second, and the tick time (MSPT): mean, p50, p99 and max;
//! - chunk latency: from a bot crossing into a chunk to each chunk that this brings into its view arriving;
//! - the round trip of an action: from a dig's end or a placing to the block change coming back;
//! - the process's memory (server and bots), from the operating system.
//!
//! Measure with memory to spare. With the machine's memory nearly all in use, ticks page out and take seconds, and
//! Windows cannot grow a thread's stack, which it reports as the thread overflowing it.

use pc_core::EntityId;
use pc_protocol::packet::{PlayerAction, PlayerPosition, Rotation};
use pc_protocol::{ClientLink, ClientboundPacket, PROTOCOL_VERSION, ServerboundPacket, WorldSettings};
use pc_server::command::CommandIssuer;
use pc_server::net::{AcceptorConfig, ConnectionAcceptor};
use pc_server::stats::Stats;
use pc_server::{MinecraftServer, ServerOptions};
use pc_world::block::blocks;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

const TICK: Duration = Duration::from_millis(50);
/// Walking speed: b1.7.3's 4.3 m/s.
const STEP: f64 = 4.3 / 20.0;

struct Args {
    bots: usize,
    warmup: u64,
    seconds: u64,
    view: i32,
}

fn args() -> Args {
    let mut a = Args { bots: 100, warmup: 30, seconds: 60, view: 10 };
    let mut it = std::env::args().skip(1);
    while let Some(flag) = it.next() {
        let value = it.next().and_then(|v| v.parse::<u64>().ok()).expect("a number after each flag");
        match flag.as_str() {
            "--bots" => a.bots = value as usize,
            "--warmup" => a.warmup = value,
            "--seconds" => a.seconds = value,
            "--view" => a.view = value as i32,
            _ => panic!("unknown flag {flag}"),
        }
    }
    a
}

/// What the bots measure, in milliseconds, once `measuring` is set.
#[derive(Default)]
struct Samples {
    chunk_latency: Vec<f64>,
    dig_round_trip: Vec<f64>,
    place_round_trip: Vec<f64>,
}

/// The feet height of each column of each chunk a bot has been sent, at `z << 4 | x`.
type Ground = HashMap<(i32, i32), Box<[u8; 256]>>;

/// What every bot shares: where the ground is, and the samples.
struct Shared {
    ground: RwLock<Ground>,
    samples: Mutex<Samples>,
    measuring: AtomicBool,
    stop: AtomicBool,
    logged_in: AtomicUsize,
    /// At the end: how far out the bots got, how many of their moves the server refused, and how many it let go.
    distance: Mutex<f64>,
    corrections: AtomicUsize,
    left: AtomicUsize,
}

impl Shared {
    fn feet(&self, x: i32, z: i32) -> Option<f64> {
        let ground = self.ground.read().unwrap();
        ground.get(&(x >> 4, z >> 4)).map(|h| h[((z & 15) << 4 | (x & 15)) as usize] as f64)
    }

    /// The highest ground under a player's box (0.6 wide) standing at `x`, `z`.
    fn feet_under_box(&self, x: f64, z: f64) -> Option<f64> {
        let mut top: Option<f64> = None;
        for bx in (x - 0.3).floor() as i32..=(x + 0.3).floor() as i32 {
            for bz in (z - 0.3).floor() as i32..=(z + 0.3).floor() as i32 {
                let feet = self.feet(bx, bz)?;
                top = Some(top.map_or(feet, |t| t.max(feet)));
            }
        }
        top
    }

    /// The feet height of each column of a whole chunk the server sent (a 16 × 128 × 16 region, in b1.7.3's layout:
    /// the blocks first, column by column): one above the highest block that stops a walker or holds a liquid.
    fn learn(&self, region: &pc_protocol::BlockRegion) {
        let key = (region.x >> 4, region.z >> 4);
        if self.ground.read().unwrap().contains_key(&key) {
            return;
        }
        let blocks_of = region.data();
        let mut heights = Box::new([0u8; 256]);
        for x in 0..16usize {
            for z in 0..16usize {
                let column = &blocks_of[(x * 16 + z) * 128..(x * 16 + z) * 128 + 128];
                let top = (1..128).rev().find(|&y| {
                    let id = column[y] as i32;
                    id != 0
                        && blocks().get(id).is_some_and(|b| b.material().blocks_motion() || b.material().is_liquid())
                });
                heights[z << 4 | x] = top.map_or(0, |y| y + 1) as u8;
            }
        }
        self.ground.write().unwrap().insert(key, heights);
    }
}

/// A dig or placing waiting for its block change.
struct Waiting {
    pos: (i32, i32, i32),
    since: Instant,
    dig: bool,
}

/// One bot: its link and what it knows.
struct Bot {
    link: ClientLink,
    id: Option<EntityId>,
    pos: Option<(f64, f64, f64)>,
    heading: f64,
    random: pc_core::JavaRandom,
    chunk: Option<(i32, i32)>,
    /// When each chunk came into view by the bot's moving, until it arrives.
    wanted: HashMap<(i32, i32), Instant>,
    view: i32,
    ticks: u64,
    /// The block being dug and the tick digging began.
    digging: Option<((i32, i32, i32), u64)>,
    waiting: Vec<Waiting>,
    next_action: u64,
    /// The server's teleports after the first: moves it refused.
    corrections: u32,
}

impl Bot {
    fn handle(&mut self, shared: &Shared, packet: ClientboundPacket) {
        match packet {
            ClientboundPacket::Welcome { entity, .. } => self.id = Some(entity),
            ClientboundPacket::KeepAlive { id } => {
                let _ = self.link.send(ServerboundPacket::KeepAlive { id });
            }
            ClientboundPacket::MovePlayer { pos: Some(p), rot, .. } => {
                // The server sends its eyes as `y` and its feet as `y_view`; the client answers the other way round.
                if self.pos.is_some() {
                    self.corrections += 1;
                }
                self.pos = Some((p.x, p.y_view, p.z));
                let pos = Some(PlayerPosition { x: p.x, y: p.y_view, y_view: p.y, z: p.z });
                let _ = self.link.send(ServerboundPacket::MovePlayer { pos, rot, on_ground: false });
            }
            ClientboundPacket::SetHealth { health } if health <= 0 => {
                let _ = self.link.send(ServerboundPacket::Respawn { dimension: 0 });
            }
            ClientboundPacket::BlockUpdate { x, y, z, .. } => self.changed(shared, x, y, z),
            ClientboundPacket::ChunkBlocksUpdate { chunk_x, chunk_z, changes } => {
                for c in changes {
                    self.changed(shared, chunk_x * 16 + c.x as i32, c.y as i32, chunk_z * 16 + c.z as i32);
                }
            }
            ClientboundPacket::BlockRegion(region) => {
                if (region.xs, region.ys, region.zs) == (16, 128, 16) {
                    // A whole chunk.
                    shared.learn(&region);
                    if let Some(since) = self.wanted.remove(&(region.x >> 4, region.z >> 4))
                        && shared.measuring.load(Ordering::Relaxed)
                    {
                        shared.samples.lock().unwrap().chunk_latency.push(ms(since.elapsed()));
                    }
                }
                let waiting = std::mem::take(&mut self.waiting);
                for w in waiting {
                    let (x, y, z) = w.pos;
                    let inside = (region.x..region.x + region.xs).contains(&x)
                        && (region.y..region.y + region.ys).contains(&y)
                        && (region.z..region.z + region.zs).contains(&z);
                    if inside { self.record(shared, &w) } else { self.waiting.push(w) }
                }
            }
            _ => {}
        }
    }

    fn changed(&mut self, shared: &Shared, x: i32, y: i32, z: i32) {
        if let Some(i) = self.waiting.iter().position(|w| w.pos == (x, y, z)) {
            let w = self.waiting.swap_remove(i);
            self.record(shared, &w);
        }
    }

    fn record(&self, shared: &Shared, w: &Waiting) {
        if shared.measuring.load(Ordering::Relaxed) {
            let mut s = shared.samples.lock().unwrap();
            let list = if w.dig { &mut s.dig_round_trip } else { &mut s.place_round_trip };
            list.push(ms(w.since.elapsed()));
        }
    }

    /// One tick of the bot: dig, place or walk, then say where it is.
    fn tick(&mut self, shared: &Shared, spawn: (f64, f64)) {
        self.ticks += 1;
        let Some((x, y, z)) = self.pos else { return };
        if let Some(((bx, by, bz), started)) = self.digging {
            if self.ticks - started >= 12 {
                self.send_action(PlayerAction::StopDestroy, bx, by, bz);
                self.waiting.push(Waiting { pos: (bx, by, bz), since: Instant::now(), dig: true });
                // Put a block of dirt back on the one below, through its top face.
                let _ = self.link.send(ServerboundPacket::UseItem { x: bx, y: by - 1, z: bz, face: 1, item: None });
                self.waiting.push(Waiting { pos: (bx, by, bz), since: Instant::now(), dig: false });
                self.digging = None;
            }
            self.say(x, y, z, true);
            return;
        }
        let (dx, dz) = (-self.heading.sin(), self.heading.cos());
        let far_from_spawn = (x - spawn.0).abs().max((z - spawn.1).abs()) > 24.0;
        if far_from_spawn && self.ticks >= self.next_action {
            self.next_action = self.ticks + 80 + self.random.next_int_bounded(40) as u64;
            let (bx, bz) = ((x + dx * 1.5).floor() as i32, (z + dz * 1.5).floor() as i32);
            if let Some(feet) = shared.feet(bx, bz)
                && (feet - y).abs() < 1.0
            {
                let by = feet as i32 - 1;
                self.send_action(PlayerAction::StartDestroy, bx, by, bz);
                self.digging = Some(((bx, by, bz), self.ticks));
                self.say(x, y, z, true);
                return;
            }
        }
        if self.random.next_int_bounded(200) == 0 {
            self.heading += (self.random.next_double() - 0.5) * std::f64::consts::PI;
        }
        let (nx, nz) = (x + dx * STEP, z + dz * STEP);
        let (Some(here), Some(there)) = (shared.feet_under_box(x, z), shared.feet_under_box(nx, nz)) else {
            // The ground ahead has not arrived yet.
            self.say(x, y, z, true);
            return;
        };
        if there - y > 1.0 || y - there > 3.0 {
            // A wall or a tree ahead, or a drop that hurts: a player would turn, and so does the bot.
            self.heading += std::f64::consts::FRAC_PI_2 + self.random.next_double() * std::f64::consts::PI;
            self.say(x, y, z, true);
            return;
        }
        // The server moves the player up or down first, then across, and its box is 0.6 wide: a step up is climbed in
        // one move, and a drop is taken on the next one, from above the lower ground.
        let ny = here.max(there);
        self.pos = Some((nx, ny, nz));
        self.say(nx, ny, nz, true);
        let chunk = ((nx.floor() as i32) >> 4, (nz.floor() as i32) >> 4);
        if self.chunk != Some(chunk) {
            if let Some(old) = self.chunk {
                let now = Instant::now();
                for cx in chunk.0 - self.view..=chunk.0 + self.view {
                    for cz in chunk.1 - self.view..=chunk.1 + self.view {
                        if (cx - old.0).abs() > self.view || (cz - old.1).abs() > self.view {
                            self.wanted.insert((cx, cz), now);
                        }
                    }
                }
                self.wanted
                    .retain(|&(cx, cz), _| (cx - chunk.0).abs() <= self.view && (cz - chunk.1).abs() <= self.view);
            }
            self.chunk = Some(chunk);
        }
    }

    fn say(&self, x: f64, y: f64, z: f64, on_ground: bool) {
        let pos = Some(PlayerPosition { x, y, y_view: y + 1.62, z });
        let rot = Some(Rotation { y_rot: self.heading.to_degrees() as f32, x_rot: 0.0 });
        let _ = self.link.send(ServerboundPacket::MovePlayer { pos, rot, on_ground });
    }

    fn send_action(&self, action: PlayerAction, x: i32, y: i32, z: i32) {
        let _ = self.link.send(ServerboundPacket::PlayerAction { action, x, y, z, face: 1 });
    }
}

fn bot_thread(n: usize, address: SocketAddr, shared: Arc<Shared>, view: i32, spawn: (f64, f64)) {
    let link = match pc_protocol::tcp::connect(address) {
        Ok(link) => link,
        Err(e) => {
            eprintln!("bot {n} could not connect: {e}");
            return;
        }
    };
    let _ = link.send(ServerboundPacket::Hello { protocol: PROTOCOL_VERSION, username: format!("Bot{n}") });
    let mut random = pc_core::JavaRandom::new(n as i64);
    let heading = random.next_double() * std::f64::consts::TAU;
    let mut bot = Bot {
        link,
        id: None,
        pos: None,
        heading,
        random,
        chunk: None,
        wanted: HashMap::new(),
        view,
        ticks: 0,
        digging: None,
        waiting: Vec::new(),
        next_action: 0,
        corrections: 0,
    };
    let mut counted = false;
    let mut next = Instant::now();
    while !shared.stop.load(Ordering::Relaxed) && bot.link.is_open() {
        while let Ok(Some(packet)) = bot.link.try_recv() {
            bot.handle(&shared, packet);
        }
        if bot.id.is_some() && !counted {
            counted = true;
            shared.logged_in.fetch_add(1, Ordering::Relaxed);
        }
        bot.tick(&shared, spawn);
        bot.link.flush();
        next += TICK;
        if let Some(wait) = next.checked_duration_since(Instant::now()) {
            std::thread::sleep(wait);
        } else {
            next = Instant::now();
        }
    }
    if let Some((x, _, z)) = bot.pos {
        *shared.distance.lock().unwrap() += (x - spawn.0).hypot(z - spawn.1);
    }
    shared.corrections.fetch_add(bot.corrections as usize, Ordering::Relaxed);
    if let Some(reason) = bot.link.close_reason()
        && !shared.stop.load(Ordering::Relaxed)
    {
        shared.left.fetch_add(1, Ordering::Relaxed);
        eprintln!("bot {n} left: {reason}");
    }
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    sorted[((p * sorted.len() as f64).ceil() as usize).clamp(1, sorted.len()) - 1]
}

fn summary(name: &str, mut v: Vec<f64>) {
    v.sort_by(|a, b| a.total_cmp(b));
    let mean = v.iter().sum::<f64>() / v.len().max(1) as f64;
    println!(
        "{name}: n={} mean={mean:.2} p50={:.2} p99={:.2} max={:.2} ms",
        v.len(),
        percentile(&v, 0.5),
        percentile(&v, 0.99),
        v.last().copied().unwrap_or(f64::NAN)
    );
}

/// The process's working set and its peak, in MiB, as Windows reports them.
fn memory() -> String {
    let script = format!(
        "$p = Get-Process -Id {}; '{{0:N0}} MiB (peak {{1:N0}} MiB)' -f ($p.WorkingSet64 / 1MB), ($p.PeakWorkingSet64 / 1MB)",
        std::process::id()
    );
    std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_else(|e| format!("unknown ({e})"))
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "warn".into()))
        .init();
    let a = args();
    let dir = std::path::PathBuf::from("target/bots-world");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the world's folder");

    let settings =
        WorldSettings { name: "bots".into(), level_name: None, seed: 42, username: String::new(), start_time: 0 };
    let mut options = ServerOptions::dedicated(settings, dir);
    options.view_distance = a.view;
    options.max_players = a.bots + 10;
    options.rules.allow_flight = true;
    let (incoming_tx, incoming) = crossbeam_channel::unbounded();
    let started = Instant::now();
    let mut server = MinecraftServer::new(options, incoming, Arc::new(Stats::default())).expect("the server");
    println!("start area ready in {:.1} s", started.elapsed().as_secs_f64());
    let config = AcceptorConfig { throttle: Duration::ZERO, ..AcceptorConfig::default() };
    let acceptor = ConnectionAcceptor::bind("127.0.0.1:0", config, incoming_tx).expect("a port");
    let address = acceptor.local_addr();
    let info = &server.levels[0].level.info;
    let spawn = (info.x_spawn as f64 + 0.5, info.z_spawn as f64 + 0.5);

    let shared = Arc::new(Shared {
        ground: RwLock::new(HashMap::new()),
        samples: Mutex::new(Samples::default()),
        measuring: AtomicBool::new(false),
        stop: AtomicBool::new(false),
        logged_in: AtomicUsize::new(0),
        distance: Mutex::new(0.0),
        corrections: AtomicUsize::new(0),
        left: AtomicUsize::new(0),
    });
    let mut threads = Vec::new();
    for n in 0..a.bots {
        let (shared, view) = (shared.clone(), a.view);
        threads.push(std::thread::spawn(move || bot_thread(n, address, shared, view, spawn)));
    }

    // The server's tick loop, as `MinecraftServer::run`, timing each tick.
    let mut tick_times = Vec::new();
    let mut gave = false;
    let begin = Instant::now();
    let warmup_end = begin + Duration::from_secs(a.warmup);
    let end = warmup_end + Duration::from_secs(a.seconds);
    let mut measured_ticks = 0u64;
    let mut next_tick = Instant::now();
    loop {
        let now = Instant::now();
        if now >= end {
            break;
        }
        if now < next_tick {
            std::thread::sleep(next_tick - now);
            continue;
        }
        if !gave && shared.logged_in.load(Ordering::Relaxed) == a.bots {
            gave = true;
            println!("{} bots in after {:.1} s", a.bots, begin.elapsed().as_secs_f64());
            for n in 0..a.bots {
                server.queue_command(format!("give Bot{n} 3 64"), CommandIssuer::Console);
            }
        }
        let measuring = now >= warmup_end;
        shared.measuring.store(measuring, Ordering::Relaxed);
        let t = Instant::now();
        server.tick();
        if measuring {
            tick_times.push(ms(t.elapsed()));
            measured_ticks += 1;
        }
        next_tick += TICK;
        if now > next_tick && now - next_tick > Duration::from_secs(2) {
            println!("Can't keep up! {:.0} ms behind", ms(now - next_tick));
            next_tick = now;
        }
    }
    let mem = memory();
    shared.stop.store(true, Ordering::Relaxed);
    for t in threads {
        let _ = t.join();
    }
    let players = server.hub.lock().players.len();
    server.stop();
    drop(acceptor);

    println!(
        "{} bots ({} logged in, {players} still in), view {}, {} s measured after {} s",
        a.bots,
        shared.logged_in.load(Ordering::Relaxed),
        a.view,
        a.seconds,
        a.warmup
    );
    println!("TPS {:.2}", measured_ticks as f64 / a.seconds as f64);
    summary("MSPT", tick_times);
    let samples = std::mem::take(&mut *shared.samples.lock().unwrap());
    summary("chunk latency", samples.chunk_latency);
    summary("dig round trip", samples.dig_round_trip);
    summary("place round trip", samples.place_round_trip);
    println!(
        "bots: {:.0} blocks out from the spawn on average, {} moves refused, {} let go early",
        *shared.distance.lock().unwrap() / a.bots as f64,
        shared.corrections.load(Ordering::Relaxed),
        shared.left.load(Ordering::Relaxed)
    );
    println!("memory {mem}");
    println!("chunks loaded {}", server.levels.iter().map(|l| l.level.chunks().len()).sum::<usize>());
}
