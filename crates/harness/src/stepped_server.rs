//! The integrated server, stepped by the harness on the game thread in lockstep with the client.
//!
//! The Java harness drove b1.7.3's single-player game, which had one level and no server. Here the server's level is
//! the truth and the client draws what it is sent. The harness keeps the Java harness's observable behaviour by
//! owning the server: the client's [`ServerLauncher`] makes the [`MinecraftServer`] on the game thread and leaves it
//! here instead of starting its thread. Each game tick then runs the client's tick and then exactly one server tick
//! (paused while the world is frozen), in that order, so the same script gives the same world every time. Between
//! ticks [`SteppedServer::exchange`] lets the client's packets in and the server's changes out, so the next command
//! and the next picture see what the last command did.

use parking_lot::{MappedMutexGuard, Mutex, MutexGuard};
use pc_protocol::{LocalServer, ServerLauncher, ServerStatus, WorldSettings, memory_pair};
use pc_server::server_player::send_chunk;
use pc_server::stats::Stats;
use pc_server::{MinecraftServer, ServerOptions};
use pc_world::dimension::DimensionKind;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicI32, AtomicU64, Ordering};

/// The server the client last started, with the number its stub knows it by.
type Slot = Arc<Mutex<Option<(u64, MinecraftServer)>>>;

pub struct SteppedServer {
    slot: Slot,
    /// The overworld the next world the harness opens is made with: flat or normal. Worlds the menus open are normal.
    overworld: Arc<Mutex<DimensionKind>>,
    next_id: Arc<AtomicU64>,
    saves: PathBuf,
}

impl SteppedServer {
    /// Worlds are kept in `saves`, one folder each.
    pub fn new(saves: PathBuf) -> Self {
        SteppedServer {
            slot: Arc::new(Mutex::new(None)),
            overworld: Arc::new(Mutex::new(DimensionKind::Normal)),
            next_id: Arc::new(AtomicU64::new(1)),
            saves,
        }
    }

    /// The client's launcher: makes the world's server on the calling thread (the game thread) and keeps it here.
    pub fn launcher(&self) -> ServerLauncher {
        let slot = self.slot.clone();
        let overworld = self.overworld.clone();
        let next_id = self.next_id.clone();
        let saves = self.saves.clone();
        Box::new(move |settings: &WorldSettings| {
            let world_dir = saves.join(&settings.name);
            let mut options = ServerOptions::integrated(settings.clone(), Some(world_dir));
            options.overworld = overworld.lock().clone();
            let (client, server_end) = memory_pair();
            let (incoming_tx, incoming) = crossbeam_channel::unbounded();
            incoming_tx.send(server_end).map_err(|e| e.to_string())?;
            let mut server = MinecraftServer::new(options, incoming, Arc::new(Stats::default()))?;
            // Singleplayer's view follows how far the client draws (WP11).
            let view = Arc::new(AtomicI32::new(0));
            server.follow_client_view(view.clone());
            let id = next_id.fetch_add(1, Ordering::Relaxed);
            let old = slot.lock().replace((id, server));
            if let Some((_, mut old)) = old {
                // A server the client never stopped: stop it now, so its world is saved.
                old.stop();
            }
            Ok((Box::new(Stub { slot: slot.clone(), id, view }) as Box<dyn LocalServer>, client))
        })
    }

    /// Sets the overworld the next world is made with.
    pub fn set_overworld(&self, kind: DimensionKind) {
        *self.overworld.lock() = kind;
    }

    pub fn is_running(&self) -> bool {
        self.slot.lock().is_some()
    }

    /// The server, while one runs. Never hold it across a call into the client, which may start or stop servers.
    pub fn get(&self) -> Option<MappedMutexGuard<'_, MinecraftServer>> {
        MutexGuard::try_map(self.slot.lock(), |s| s.as_mut().map(|(_, server)| server)).ok()
    }

    /// One server tick. A frozen world's server runs paused: it reads packets, sends changes and tracks entities, but
    /// its levels stand still. Chunks the background has made are taken in either way. Natural spawning follows the
    /// harness's `spawning`.
    pub fn tick(&self, frozen: bool, client_paused: bool, mob_spawning: bool) {
        let Some(mut s) = self.get() else { return };
        s.paused = frozen || client_paused;
        s.options.spawn_monsters = mob_spawning;
        s.options.spawn_animals = mob_spawning;
        s.tick();
        if s.paused {
            for level in &mut s.levels {
                if level.cache.is_background() {
                    level.cache.pump(&mut level.level);
                }
            }
        }
    }

    /// Lets the client's packets in and the server's changes out, between ticks.
    pub fn exchange(&self) {
        if let Some(mut s) = self.get() {
            s.exchange();
        }
    }

    /// Sends each player every chunk of its view that is made, at once, rather than a few a tick: for pictures and
    /// for waiting on the world. Returns how many chunks of the views are still being made.
    pub fn send_all_chunks(&self) -> usize {
        let Some(mut s) = self.get() else { return 0 };
        let s = &mut *s;
        for level in &mut s.levels {
            if level.cache.is_background() {
                level.cache.pump(&mut level.level);
            }
        }
        let mut missing = 0;
        for c in s.connections.iter().filter(|c| !c.gone) {
            let li = s.level_index(c.dimension);
            let level = &mut s.levels[li].level;
            let chunks: Vec<_> = {
                let mut hub = s.hub.lock();
                let Some(p) = hub.player_mut(c.id) else { continue };
                let (ready, waiting): (Vec<_>, Vec<_>) =
                    p.unsent_chunks.drain(..).partition(|pos| level.has_chunk(pos.x, pos.z));
                missing += waiting.len();
                p.unsent_chunks = waiting;
                ready
            };
            for pos in chunks {
                send_chunk(&c.link, level, pos);
            }
            c.link.flush();
        }
        missing
    }

    /// Stops the server, saving its world.
    pub fn stop(&self) {
        let server = self.slot.lock().take();
        if let Some((_, mut server)) = server {
            server.stop();
        }
    }
}

/// What the client holds of a server the harness steps: stopping it stops and saves the server, unless the client has
/// since started another.
struct Stub {
    slot: Slot,
    id: u64,
    /// How far the client draws, in chunks, which the server's view follows.
    view: Arc<AtomicI32>,
}

impl LocalServer for Stub {
    fn status(&self) -> ServerStatus {
        ServerStatus::default()
    }

    fn set_view_distance(&self, chunks: i32) {
        self.view.store(chunks, Ordering::Release);
    }

    fn stop(self: Box<Self>) {
        let mut slot = self.slot.lock();
        if slot.as_ref().is_some_and(|(id, _)| *id == self.id) {
            let (_, mut server) = slot.take().expect("checked");
            drop(slot);
            server.stop();
        }
    }
}
