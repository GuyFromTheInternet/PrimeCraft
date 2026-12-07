//! `MinecraftServer`: the authoritative game loop, 20 ticks a second.
//!
//! The same loop runs in singleplayer (on its own thread in the client's process) and as the dedicated server. Each
//! tick it logs in new connections, reads every player's packets, advances the world, sends what changed, and at the
//! end hands each TCP link what the tick queued to write in one go.
//!
//! Unlike b1.7.3's loop, it sleeps until the next tick is due instead of waking every millisecond, and measures time
//! on a monotonic clock, so a changed system clock can neither stall it nor make it race.

use crate::net::{AcceptAll, LoginCheck, PendingConnection};
use crate::session::Session;
use crate::stats::Stats;
use crossbeam_channel::Receiver;
use pc_core::EntityId;
use pc_protocol::{ClientboundPacket, ServerLink, WorldSettings};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// One tick: b1.7.3's 50 ms.
pub const TICK: Duration = Duration::from_millis(50);
/// How far behind the loop may fall before it gives up catching up (b1.7.3's 2 s).
const MAX_BEHIND: Duration = Duration::from_secs(2);

pub struct MinecraftServer {
    settings: WorldSettings,
    /// New connections, from the integrated client or from the network listener.
    incoming: Receiver<ServerLink>,
    pending: Vec<PendingConnection>,
    login_check: Box<dyn LoginCheck>,
    login_timeout: u32,
    sessions: Vec<Session>,
    /// The level's clock. (Moves into the level when `ServerLevel` is ported.)
    level_time: i64,
    tick_count: u64,
    next_entity_id: i32,
    stats: Arc<Stats>,
}

impl MinecraftServer {
    pub fn new(settings: WorldSettings, incoming: Receiver<ServerLink>, stats: Arc<Stats>) -> Self {
        let level_time = settings.start_time;
        Self {
            settings,
            incoming,
            pending: Vec::new(),
            login_check: Box::new(AcceptAll),
            login_timeout: PendingConnection::LOGIN_TIMEOUT,
            sessions: Vec::new(),
            level_time,
            tick_count: 0,
            next_entity_id: 1,
            stats,
        }
    }

    /// Who may log in (WP11's bans, white-list and player limit). Everyone, until this is called.
    pub fn set_login_check(&mut self, check: Box<dyn LoginCheck>) {
        self.login_check = check;
    }

    /// The ticks a connection has to log in; b1.7.3's 600 unless changed (tests).
    pub fn set_login_timeout(&mut self, ticks: u32) {
        self.login_timeout = ticks;
    }

    /// Players logged in.
    pub fn player_count(&self) -> usize {
        self.sessions.len()
    }

    /// Connections still logging in.
    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }

    /// Runs ticks until `stop` is set, then says goodbye to every player. Saving the world will happen here too.
    pub fn run(mut self, stop: &AtomicBool) {
        tracing::info!("server started: world \"{}\", seed {}", self.settings.name, self.settings.seed);
        let mut next_tick = Instant::now();
        while !stop.load(Ordering::Acquire) {
            let now = Instant::now();
            if now < next_tick {
                std::thread::sleep(next_tick - now);
                continue;
            }
            if now - next_tick > MAX_BEHIND {
                tracing::warn!("can't keep up! {} ms behind; skipping ahead", (now - next_tick).as_millis());
                next_tick = now;
            }
            let started = Instant::now();
            self.tick();
            self.stats.record_tick(started.elapsed());
            next_tick += TICK;
        }
        for session in &mut self.sessions {
            session.disconnect("Server closed");
        }
        for pending in &mut self.pending {
            pending.disconnect("Server closed");
        }
        // Give the links their two seconds to say so before the process can end.
        let deadline = Instant::now() + Duration::from_secs(2);
        while self.sessions.iter().any(|s| !s.is_closed()) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        tracing::info!("server stopped after {} ticks", self.tick_count);
    }

    /// One tick of the whole server.
    pub fn tick(&mut self) {
        for link in self.incoming.try_iter() {
            self.pending.push(PendingConnection::with_timeout(link, self.login_timeout));
        }
        let time = self.time_packet();
        for pending in &mut self.pending {
            if let Some(logged_in) = pending.tick(&mut *self.login_check) {
                let entity = EntityId(self.next_entity_id);
                self.next_entity_id += 1;
                let mut session = Session::join(logged_in, entity, self.settings.seed, self.level_time);
                session.send(time.clone());
                self.sessions.push(session);
            }
        }
        for session in &mut self.sessions {
            session.handle_packets();
        }

        self.level_time += 1;
        self.tick_count += 1;

        if self.tick_count.is_multiple_of(20) {
            // b1.7.3 sends the time to everyone once a second; the client counts ticks in between. The keep-alive is
            // PrimeCraft's: b1.7.3's server meant to send one every second, but its counter never moved.
            let time = self.time_packet();
            for session in &mut self.sessions {
                session.send(time.clone());
                session.keep_alive(self.tick_count as i64);
            }
        }

        for pending in &self.pending {
            pending.flush();
        }
        self.pending.retain(|p| !p.is_done());
        for session in &self.sessions {
            session.flush();
        }
        self.sessions.retain(Session::is_connected);
    }

    /// The level's clock. Fast and held time arrive with the effects screen (WP19); until then the clock runs plain.
    fn time_packet(&self) -> ClientboundPacket {
        ClientboundPacket::SetTime {
            time: self.level_time,
            tick_time: self.level_time,
            day_time_speed: 1,
            fixed_day_time: None,
        }
    }
}
