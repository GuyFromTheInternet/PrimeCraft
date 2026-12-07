//! `net.minecraft.client.Timer`, exactly: how many 20-a-second ticks are due this frame, and how far into the next one
//! the frame is drawn (`a`, the partial tick everything interpolates by).
//!
//! It reads two clocks, as Java did: the wall clock (`System.currentTimeMillis`) and the monotonic one
//! (`System.nanoTime`), and slowly corrects the second's rate by the first's (`adjust_time`). Ported as is, float and
//! double arithmetic included, because the feel of the game's motion depends on it.

use std::sync::LazyLock;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug)]
pub struct Timer {
    pub ticks_per_second: f32,
    last_time: f64,
    /// Ticks to run this frame, at most 10.
    pub ticks: i32,
    /// How far into the next tick this frame is, 0 to 1.
    pub a: f32,
    pub time_scale: f32,
    pub passed_time: f32,
    last_ms: i64,
    last_ms_sys_time: i64,
    passed_ms: i64,
    adjust_time: f64,
}

/// `System.currentTimeMillis()`.
fn current_time_millis() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// `System.nanoTime()`; its origin is arbitrary in Java too.
fn nano_time() -> i64 {
    static ORIGIN: LazyLock<Instant> = LazyLock::new(Instant::now);
    ORIGIN.elapsed().as_nanos() as i64
}

impl Timer {
    pub fn new(ticks_per_second: f32) -> Self {
        Self {
            ticks_per_second,
            last_time: 0.0,
            ticks: 0,
            a: 0.0,
            time_scale: 1.0,
            passed_time: 0.0,
            last_ms: current_time_millis(),
            last_ms_sys_time: nano_time() / 1_000_000,
            passed_ms: 0,
            adjust_time: 1.0,
        }
    }

    /// `advanceTime()`: call once per frame, then run [`Timer::ticks`] ticks and draw at [`Timer::a`].
    pub fn advance_time(&mut self) {
        let now_ms = current_time_millis();
        let passed_ms = now_ms - self.last_ms;
        let ms_sys_time = nano_time() / 1_000_000;
        let now = ms_sys_time as f64 / 1000.0;
        if passed_ms > 1000 || passed_ms < 0 {
            self.last_time = now;
        } else {
            self.passed_ms += passed_ms;
            if self.passed_ms > 1000 {
                let passed_ms_sys_time = ms_sys_time - self.last_ms_sys_time;
                let adjust_time_t = self.passed_ms as f64 / passed_ms_sys_time as f64;
                self.adjust_time += (adjust_time_t - self.adjust_time) * 0.2_f32 as f64;
                self.last_ms_sys_time = ms_sys_time;
                self.passed_ms = 0;
            }
            if self.passed_ms < 0 {
                self.last_ms_sys_time = ms_sys_time;
            }
        }
        self.last_ms = now_ms;
        let mut passed_seconds = (now - self.last_time) * self.adjust_time;
        self.last_time = now;
        if passed_seconds < 0.0 {
            passed_seconds = 0.0;
        }
        if passed_seconds > 1.0 {
            passed_seconds = 1.0;
        }
        self.passed_time =
            (self.passed_time as f64 + passed_seconds * self.time_scale as f64 * self.ticks_per_second as f64) as f32;
        self.ticks = self.passed_time as i32;
        self.passed_time -= self.ticks as f32;
        if self.ticks > 10 {
            self.ticks = 10;
        }
        self.a = self.passed_time;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn about_twenty_ticks_a_second() {
        let mut timer = Timer::new(20.0);
        timer.advance_time();
        let mut ticks = 0;
        let start = Instant::now();
        while start.elapsed().as_millis() < 500 {
            std::thread::sleep(std::time::Duration::from_millis(5));
            timer.advance_time();
            ticks += timer.ticks;
            assert!((0.0..1.0).contains(&timer.a));
        }
        assert!((8..=12).contains(&ticks), "{ticks} ticks in half a second");
    }
}
