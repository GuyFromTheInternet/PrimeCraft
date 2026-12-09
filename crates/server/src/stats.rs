//! How the server is doing: ticks a second and the mean tick time, for the client's debug screen and the console's
//! `tps` (not in b1.7.3).

use pc_protocol::ServerStatus;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How the server is doing, written by its thread each tick and read by anyone (the client's debug screen, the
/// dedicated server's console).
#[derive(Debug)]
pub struct Stats {
    inner: Mutex<Inner>,
}

#[derive(Debug)]
struct Inner {
    ticks: u64,
    /// Mean tick time, eased over about the last second.
    mspt: f32,
    window_start: Instant,
    window_ticks: u32,
    tps: f32,
}

impl Default for Stats {
    fn default() -> Self {
        Self {
            inner: Mutex::new(Inner { ticks: 0, mspt: 0.0, window_start: Instant::now(), window_ticks: 0, tps: 0.0 }),
        }
    }
}

impl Stats {
    pub fn record_tick(&self, took: Duration) {
        let mut s = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        s.ticks += 1;
        let ms = took.as_secs_f32() * 1000.0;
        s.mspt = if s.ticks == 1 { ms } else { s.mspt + (ms - s.mspt) * 0.05 };
        s.window_ticks += 1;
        let elapsed = s.window_start.elapsed();
        if elapsed >= Duration::from_secs(1) {
            s.tps = s.window_ticks as f32 / elapsed.as_secs_f32();
            s.window_ticks = 0;
            s.window_start = Instant::now();
        }
    }

    pub fn snapshot(&self) -> ServerStatus {
        let s = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        ServerStatus { ticks: s.ticks, mspt: s.mspt, tps: s.tps }
    }
}
