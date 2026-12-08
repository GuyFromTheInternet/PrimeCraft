//! The dedicated server: the loop on the main thread, a console on another, and a listener whose TCP links join the
//! loop through the same `incoming` channel the integrated server's in-memory link does.

use crate::net::{AcceptorConfig, ConnectionAcceptor};
use crate::server::{MinecraftServer, ServerOptions};
use crate::stats::Stats;
use pc_protocol::WorldSettings;
use std::io::BufRead;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Runs a dedicated server for `settings`, listening on `address`, until `stop` is typed on the console (or stdin
/// closes). Fails only if it cannot listen.
pub fn run_dedicated(settings: WorldSettings, address: SocketAddr) -> std::io::Result<()> {
    let stop = Arc::new(AtomicBool::new(false));
    let stats = Arc::new(Stats::default());
    let (incoming_tx, incoming) = crossbeam_channel::unbounded();
    let mut acceptor = ConnectionAcceptor::bind(address, AcceptorConfig::default(), incoming_tx)?;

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

    let world_dir = std::path::PathBuf::from(&settings.name);
    match MinecraftServer::new(ServerOptions::dedicated(settings, world_dir), incoming, stats) {
        Ok(server) => server.run(&stop),
        Err(e) => tracing::error!("the world could not be opened: {e}"),
    }
    acceptor.stop();
    Ok(())
}
