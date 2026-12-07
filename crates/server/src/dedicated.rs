//! The dedicated server: the loop on the main thread, a console on another.
//!
//! The network listener (TCP links into the same `incoming` channel the integrated server uses) is its own work
//! package; until it lands the dedicated server runs the world with nobody able to join.

use crate::server::MinecraftServer;
use crate::stats::Stats;
use pc_protocol::WorldSettings;
use std::io::BufRead;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Runs a dedicated server for `settings` until `stop` is typed on the console (or stdin closes).
pub fn run_dedicated(settings: WorldSettings) {
    let stop = Arc::new(AtomicBool::new(false));
    let stats = Arc::new(Stats::default());
    let (_incoming_tx, incoming) = crossbeam_channel::unbounded();

    let console_stop = stop.clone();
    let console_stats = stats.clone();
    let _ = std::thread::Builder::new().name("Server console handler".into()).spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            match line.trim() {
                "" => {}
                "stop" => break,
                "tps" => {
                    let s = console_stats.snapshot();
                    println!("{:.1} TPS, {:.2} ms per tick, {} ticks", s.tps, s.mspt, s.ticks);
                }
                other => println!("Unknown command \"{other}\". Commands: stop, tps"),
            }
        }
        console_stop.store(true, Ordering::Release);
    });

    MinecraftServer::new(settings, incoming, stats).run(&stop);
}
