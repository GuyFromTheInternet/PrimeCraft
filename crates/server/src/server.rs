//! `MinecraftServer`: the authoritative game loop, 20 ticks a second.
//!
//! The same loop runs in singleplayer (on its own thread in the client's process) and as the dedicated server. Each
//! tick it reads every player's packets, advances the world, and sends what changed.
//!
//! Unlike b1.7.3's loop, it sleeps until the next tick is due instead of waking every millisecond, and measures time
//! on a monotonic clock, so a changed system clock can neither stall it nor make it race.

use crate::session::Session;
use crate::stats::Stats;
use crossbeam_channel::Receiver;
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
        Self { settings, incoming, sessions: Vec::new(), level_time, tick_count: 0, next_entity_id: 1, stats }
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
        tracing::info!("server stopped after {} ticks", self.tick_count);
    }

    /// One tick of the whole server.
    pub fn tick(&mut self) {
        for link in self.incoming.try_iter() {
            self.sessions.push(Session::new(link));
        }
        for session in &mut self.sessions {
            session.handle_packets(&mut self.next_entity_id, self.level_time);
        }
        self.sessions.retain(Session::is_connected);

        self.level_time += 1;
        self.tick_count += 1;

        if self.tick_count.is_multiple_of(20) {
            // b1.7.3 sends the time to everyone once a second; the client counts ticks in between.
            let time = self.level_time;
            for session in self.sessions.iter_mut().filter(|s| s.is_playing()) {
                session.send(ClientboundPacket::SetTime { time });
                session.keep_alive(self.tick_count as i64);
            }
        }
    }
}
