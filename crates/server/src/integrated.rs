//! The server inside the client, for singleplayer: the same [`MinecraftServer`] on its own thread, joined by an
//! in-memory link.
//!
//! The world is the folder the client names (`<game dir>/saves/<world>`), read and saved as b1.7.3's single-player
//! game did; with no folder it is made in memory from the seed and never saved.

use crate::server::{MinecraftServer, ServerOptions};
use crate::stats::Stats;
use pc_protocol::{ClientLink, LocalServer, ServerStatus, WorldSettings, memory_pair};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;

pub struct IntegratedServer {
    thread: Option<JoinHandle<()>>,
    stop: Arc<AtomicBool>,
    stats: Arc<Stats>,
}

/// Starts a server for `settings` on a new thread, with its world in `world_dir` (none: in memory), and returns it
/// with the client's end of a link to it. The world is opened and its start area made on the server's thread; the
/// client waits for its first packets meanwhile.
pub fn start_integrated(
    settings: &WorldSettings,
    world_dir: Option<PathBuf>,
) -> std::io::Result<(IntegratedServer, ClientLink)> {
    let (client, server_end) = memory_pair();
    let (incoming_tx, incoming) = crossbeam_channel::unbounded();
    incoming_tx.send(server_end).expect("the receiver is alive here");
    let stop = Arc::new(AtomicBool::new(false));
    let stats = Arc::new(Stats::default());
    let options = ServerOptions::integrated(settings.clone(), world_dir);
    let thread_stop = stop.clone();
    let thread_stats = stats.clone();
    let thread = std::thread::Builder::new().name("Server thread".into()).spawn(move || {
        // Kept alive so LAN play can hand the loop more links later.
        let _incoming_tx = incoming_tx;
        match MinecraftServer::new(options, incoming, thread_stats) {
            Ok(server) => server.run(&thread_stop),
            Err(e) => tracing::error!("the world could not be opened: {e}"),
        }
    })?;
    Ok((IntegratedServer { thread: Some(thread), stop, stats }, client))
}

impl LocalServer for IntegratedServer {
    fn status(&self) -> ServerStatus {
        self.stats.snapshot()
    }

    fn stop(mut self: Box<Self>) {
        self.shutdown();
    }
}

impl IntegratedServer {
    fn shutdown(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            if thread.join().is_err() {
                tracing::error!("the server thread panicked");
            }
        }
    }
}

impl Drop for IntegratedServer {
    fn drop(&mut self) {
        self.shutdown();
    }
}
