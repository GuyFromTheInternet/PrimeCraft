//! `MinecraftServer`: the authoritative game loop, 20 ticks a second, with the players' side of it (Java's
//! `ServerPlayers`: logging in, joining, leaving, respawning, saving).
//!
//! The same loop runs in singleplayer (on its own thread in the client's process, [`ServerKind::Integrated`]) and as
//! the dedicated server. Each tick it advances the levels, logs in new connections, reads every player's packets,
//! sends the changed blocks and the moved entities, and at the end hands each TCP link what the tick queued to write
//! in one go.
//!
//! Unlike b1.7.3's loop, it sleeps until the next tick is due instead of waking every millisecond, and measures time
//! on a monotonic clock, so a changed system clock can neither stall it nor make it race.
//!
//! **Singleplayer** follows b1.7.3's single-player game where it differed from the server: the world is read and
//! saved as singleplayer's (the player in `level.dat`), entities tick before the level, the game pauses with the
//! client's pause screen, the spawn is not protected and the player's moves are not checked. Its client is b1.7.3's
//! multiplayer client, so the player still moves, digs and uses items through the packets.

use crate::chunk_cache::{CacheKind, ServerChunkCache, ensure_at};
use crate::command::{CommandIssuer, QueuedCommand};
use crate::hub::{Hub, HubPlayer, HubRef, dim_index};
use crate::net::{AcceptAll, LoggedIn, LoginCheck, LoginRequest, LoginVerdict, PendingConnection};
use crate::player_view_map::ChunkWork;
use crate::server_level::ServerLevel;
use crate::server_player::{PlayerRules, ServerPlayer, send_chunk};
use crate::server_players::PlayerLists;
use crate::server_properties::ServerProperties;
use crate::stats::Stats;
use crossbeam_channel::{Receiver, Sender};
use pc_core::EntityId;
use pc_core::pos::BlockPos;
use pc_core::pos::ChunkPos;
use pc_protocol::packet::{ClientboundPacket, LevelNotice};
use pc_protocol::{ServerLink, WorldSettings};
use pc_storage::level_info::{level_info, store_level_info};
use pc_storage::{LevelData, LevelStorage, McRegionLevelStorage, PlayerIo, SavedDataStorage};
use pc_world::dimension::DimensionKind;
use pc_world::entity::Entity;
use pc_world::level::mob_spawner::MobSpawner;
use pc_world::level::portal_forcer::PortalForcer;
use pc_world::level::{EntityArena, Level};
use pc_worldgen::population::LevelGenerator;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::time::{Duration, Instant};

/// One tick: b1.7.3's 50 ms.
pub const TICK: Duration = Duration::from_millis(50);
/// How far behind the loop may fall before it gives up catching up (b1.7.3's 2 s).
const MAX_BEHIND: Duration = Duration::from_secs(2);

/// Which game the server plays: see the module docs.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ServerKind {
    Integrated,
    Dedicated,
}

/// How a server is set up.
#[derive(Clone, Debug)]
pub struct ServerOptions {
    pub kind: ServerKind,
    /// The world: its name, seed and starting time (for a new one).
    pub settings: WorldSettings,
    /// The world's folder; `None` keeps the world in memory, never saved.
    pub world_dir: Option<PathBuf>,
    /// `view-distance`, in chunks.
    pub view_distance: i32,
    /// `max-players`.
    pub max_players: usize,
    pub rules: PlayerRules,
    /// `spawn-monsters`.
    pub spawn_monsters: bool,
    /// `spawn-animals`.
    pub spawn_animals: bool,
    /// The level's difficulty: singleplayer's options (2, normal, by default); the server's `spawn-monsters` (1 or 0).
    pub difficulty: i32,
    /// Chunks are read and made off the tick thread. Exact runs do it on the tick thread, as b1.7.3 did.
    pub background: bool,
    /// The overworld's kind: b1.7.3's, or PrimeCraft's flat world.
    pub overworld: DimensionKind,
}

impl ServerOptions {
    /// Singleplayer's: the world in `world_dir` (or in memory), the client's view distance of 10 chunks.
    pub fn integrated(settings: WorldSettings, world_dir: Option<PathBuf>) -> Self {
        ServerOptions {
            kind: ServerKind::Integrated,
            settings,
            world_dir,
            view_distance: 10,
            max_players: 1,
            rules: PlayerRules::integrated(),
            spawn_monsters: true,
            spawn_animals: true,
            difficulty: 2,
            background: !pc_core::randoms::is_exact(),
            overworld: DimensionKind::Normal,
        }
    }

    /// The dedicated server's defaults (`server.properties` as b1.7.3 wrote it first).
    pub fn dedicated(settings: WorldSettings, world_dir: PathBuf) -> Self {
        ServerOptions {
            kind: ServerKind::Dedicated,
            settings,
            world_dir: Some(world_dir),
            view_distance: 10,
            max_players: 20,
            rules: PlayerRules { integrated: false, pvp: true, allow_nether: true, allow_flight: false },
            spawn_monsters: true,
            spawn_animals: true,
            difficulty: 1,
            background: !pc_core::randoms::is_exact(),
            overworld: DimensionKind::Normal,
        }
    }
}

/// A logged-in player's connection (`PlayerPacketListener`'s link half).
pub struct Connection {
    pub id: EntityId,
    pub name: String,
    pub link: Arc<ServerLink>,
    /// The dimension its player is in.
    pub dimension: i32,
    /// Gone: left, kicked or lost.
    pub gone: bool,
}

/// See the module docs.
pub struct MinecraftServer {
    pub options: ServerOptions,
    /// New connections, from the integrated client or from the network listener.
    incoming: Receiver<ServerLink>,
    pending: Vec<PendingConnection>,
    login_check: Box<dyn LoginCheck>,
    login_timeout: u32,
    pub hub: HubRef,
    /// The overworld, then the Nether (`levels[0]`, `levels[1]`).
    pub levels: Vec<ServerLevel>,
    /// The world's files; `None` for a world in memory.
    pub storage: Option<Box<dyn LevelStorage>>,
    player_io: Option<PlayerIo>,
    pub connections: Vec<Connection>,
    pub tick_count: u64,
    /// The client's pause screen is open (singleplayer).
    pub paused: bool,
    stats: Arc<Stats>,
    /// `MobSpawner`'s static set, one for all the levels, kept as long as the server runs. (WP11: public for the test
    /// harness's `tickbench`, which ticks a level by itself.)
    pub spawner: MobSpawner,
    /// The level that holds what Java kept once for all its levels ([`MinecraftServer::share_with`]).
    shared_at: usize,
    /// Singleplayer: the level the player is in, the one that runs. b1.7.3's single-player game had one level at a time.
    active: usize,
    /// The dedicated server's lists of banned players and addresses, operators and the white-listed.
    pub lists: Option<PlayerLists>,
    /// The dedicated server's `server.properties`, which the white-list command writes to.
    pub properties: Option<ServerProperties>,
    /// `pendingCommands`: from the console's thread and from operators, run at the end of a tick.
    commands: (Sender<QueuedCommand>, Receiver<QueuedCommand>),
    /// The `stop` command was given: the loop ends after this tick.
    stop_requested: bool,
    /// Singleplayer: how many chunks round the camera its client draws, as the client last said (0: not yet).
    client_view: Option<Arc<AtomicI32>>,
    /// Another game took the world ([`ServerLevel::conflict`]): nothing more is saved.
    level_conflict: bool,
}

impl MinecraftServer {
    /// Opens (or makes) the world and prepares the area round its spawn.
    pub fn new(options: ServerOptions, incoming: Receiver<ServerLink>, stats: Arc<Stats>) -> Result<Self, String> {
        let mut hub = Hub::new(options.view_distance);
        for tracker in &mut hub.trackers {
            tracker.snaps = options.kind == ServerKind::Dedicated;
        }
        let hub = hub.shared();
        let kind = match options.kind {
            ServerKind::Integrated => CacheKind::Integrated,
            ServerKind::Dedicated => CacheKind::Dedicated,
        };
        let mut storage: Option<Box<dyn LevelStorage>> = match &options.world_dir {
            Some(dir) => {
                let parent = dir.parent().map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
                let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let storage = McRegionLevelStorage::new(&parent, &name, options.kind == ServerKind::Dedicated)
                    .map_err(|e| format!("the world's folder {}: {e}", dir.display()))?;
                Some(Box::new(storage))
            }
            None => None,
        };
        let player_io = storage.as_ref().and_then(|s| s.player_io());
        let (mut level_data, is_new) = match storage.as_mut().and_then(|s| s.prepare_level()) {
            Some(data) => (data, false),
            None => {
                let mut data = LevelData::new(options.settings.seed, options.settings.name.clone());
                data.set_time(options.settings.start_time);
                (data, true)
            }
        };
        let level_name = options.settings.level_name.as_ref().unwrap_or(&options.settings.name);
        level_data.set_level_name(level_name.clone());
        let level_data_dimension = level_data.get_dimension();

        let mut level = Level::new(level_info(&level_data), options.overworld.clone());
        level.is_new = is_new;
        if let Some(storage) = &storage {
            level.saved_data = Box::new(SavedDataStorage::for_storage(storage.as_ref()));
        }
        let chunk_storage = storage.as_mut().and_then(|s| s.create_chunk_storage(&level.dimension.kind));
        let generator = LevelGenerator::new(&level.dimension, level.info.seed);
        let cache = ServerChunkCache::new(generator, chunk_storage, kind, options.background);
        let mut overworld = ServerLevel::new(level, cache, storage.is_some().then_some(level_data), hub.clone());
        overworld.level.difficulty = options.difficulty;
        overworld.level.spawn_enemies = options.spawn_monsters;
        overworld.level.spawn_friendlies = options.spawn_animals;
        if is_new {
            overworld.set_initial_spawn();
        }
        let start_dimension = if options.kind == ServerKind::Integrated { level_data_dimension } else { 0 };

        let mut server = MinecraftServer {
            options,
            incoming,
            pending: Vec::new(),
            login_check: Box::new(AcceptAll),
            login_timeout: PendingConnection::LOGIN_TIMEOUT,
            hub,
            levels: vec![overworld],
            storage,
            player_io,
            connections: Vec::new(),
            tick_count: 0,
            paused: false,
            stats,
            spawner: MobSpawner::new(),
            shared_at: 0,
            active: 0,
            lists: None,
            properties: None,
            commands: crossbeam_channel::unbounded(),
            stop_requested: false,
            client_view: None,
            level_conflict: false,
        };
        if server.options.kind == ServerKind::Dedicated || start_dimension == -1 {
            server.add_nether();
        }
        server.active = server.level_index(start_dimension);
        server.prepare_levels();
        Ok(server)
    }

    /// The Nether: b1.7.3's server made it next to the overworld (`LinkedServerLevel`), reading level.dat again for
    /// it, so a new world's Nether finds a spawn of its own; it shares the overworld's saved data, and Java's statics
    /// (the entity counter, the blocks' state, `Item.random`) were one for both. Singleplayer made it on the way in, a
    /// copy of the overworld's level data (`new Level(level, dimension)`).
    fn add_nether(&mut self) {
        if self.levels.len() > 1 {
            return;
        }
        let integrated = self.is_integrated();
        let (data, is_new) = if integrated {
            let overworld = &self.levels[0];
            let mut data = overworld
                .level_data
                .clone()
                .unwrap_or_else(|| LevelData::new(self.options.settings.seed, self.level_name()));
            store_level_info(&mut data, &overworld.level.info);
            (data, false)
        } else {
            match self.storage.as_mut().and_then(|s| s.prepare_level()) {
                Some(mut data) => {
                    data.set_level_name(self.level_name());
                    (data, false)
                }
                None => (LevelData::new(self.options.settings.seed, self.level_name()), true),
            }
        };
        let mut level = Level::new(level_info(&data), DimensionKind::Hell);
        level.entities = EntityArena::with_id_counter(self.levels[0].level.entities.id_counter());
        let chunk_storage = self.storage.as_mut().and_then(|s| s.create_chunk_storage(&level.dimension.kind));
        let generator = LevelGenerator::new(&level.dimension, level.info.seed);
        let kind = if integrated { CacheKind::Integrated } else { CacheKind::Dedicated };
        let cache = ServerChunkCache::new(generator, chunk_storage, kind, self.options.background);
        let mut nether = ServerLevel::new(level, cache, self.storage.is_some().then_some(data), self.hub.clone());
        nether.level.difficulty = self.levels[0].level.difficulty;
        nether.level.spawn_enemies = self.levels[0].level.spawn_enemies;
        nether.level.spawn_friendlies = self.levels[0].level.spawn_friendlies;
        if is_new {
            nether.set_initial_spawn();
        }
        self.levels.push(nether);
    }

    /// The name `level.dat` gives the world: the one the client chose for a new world, else the folder's.
    fn level_name(&self) -> String {
        self.options.settings.level_name.clone().unwrap_or_else(|| self.options.settings.name.clone())
    }

    /// Moves what Java kept once for all its levels into level `li`, the one about to be worked on: the saved data
    /// (`LinkedServerLevel` shared the overworld's), the blocks' state (static fields) and `Item.random`. The other
    /// levels hold stand-ins meanwhile, which nothing reads.
    pub fn share_with(&mut self, li: usize) {
        let from = self.shared_at;
        if from == li || li >= self.levels.len() {
            return;
        }
        let (a, b) = self.levels.split_at_mut(from.max(li));
        let (x, y) = (&mut a[from.min(li)].level, &mut b[0].level);
        std::mem::swap(&mut x.saved_data, &mut y.saved_data);
        std::mem::swap(&mut x.block_runtime, &mut y.block_runtime);
        std::mem::swap(&mut x.item_random, &mut y.item_random);
        self.shared_at = li;
    }

    /// Whether level `li` runs this tick: singleplayer's one level, or the server's overworld and, with
    /// `allow-nether`, its Nether.
    fn runs(&self, li: usize) -> bool {
        if self.is_integrated() { li == self.active } else { li == 0 || self.options.rules.allow_nether }
    }

    /// The start area of each level.
    fn prepare_levels(&mut self) {
        let started = Instant::now();
        for i in 0..self.levels.len() {
            tracing::info!("Preparing start region for level {i}");
            if !self.runs(i) {
                continue;
            }
            self.share_with(i);
            let level = &mut self.levels[i];
            let mut last = Instant::now();
            level.prepare_spawn_area(&mut |percent| {
                if last.elapsed() > Duration::from_secs(1) {
                    tracing::info!("Preparing spawn area: {percent}%");
                    last = Instant::now();
                }
            });
        }
        tracing::info!("Done preparing the start area ({} ms)", started.elapsed().as_millis());
    }

    /// Who else may not log in, asked after the dedicated server's lists (`set_files`). Everyone, until this is called.
    pub fn set_login_check(&mut self, check: Box<dyn LoginCheck>) {
        self.login_check = check;
    }

    /// The dedicated server's files: its settings and its lists of names, which decide who may log in and who is an
    /// operator.
    pub fn set_files(&mut self, properties: ServerProperties, lists: PlayerLists) {
        self.properties = Some(properties);
        self.lists = Some(lists);
        self.refresh_ops();
    }

    /// `queueCommand(command, issuer)`.
    pub fn queue_command(&self, command: impl Into<String>, issuer: CommandIssuer) {
        let _ = self.commands.0.send(QueuedCommand::new(command, issuer));
    }

    /// Where another thread (the console) queues its commands.
    pub fn command_sender(&self) -> Sender<QueuedCommand> {
        self.commands.0.clone()
    }

    /// `runCommands()`: the commands queued so far, in order. One that fails as Java's threw leaves the rest for the
    /// next tick.
    pub fn run_commands(&mut self) {
        while let Ok(queued) = self.commands.1.try_recv() {
            if let Err(e) = crate::command::handle(self, queued) {
                tracing::warn!("Unexpected exception while parsing console command: {}", e.0);
                break;
            }
        }
    }

    /// `stop()`, as the command gives it: the loop ends after this tick.
    pub fn request_stop(&mut self) {
        self.stop_requested = true;
    }

    /// Whether the `stop` command was given.
    pub fn stop_requested(&self) -> bool {
        self.stop_requested
    }

    /// How the loop keeps up.
    pub fn stats(&self) -> &Stats {
        &self.stats
    }

    /// Marks the players on the operators' list as operators, and only them. Singleplayer's player always is one.
    pub fn refresh_ops(&mut self) {
        let integrated = self.is_integrated();
        let mut hub = self.hub.lock();
        for p in &mut hub.players {
            p.op = integrated || self.lists.as_ref().is_some_and(|l| l.is_op(&p.name));
        }
    }

    /// The connection of the player of that name on now, in any case: the first, or (`last`) the last.
    pub fn connection_named(&self, name: &str, last: bool) -> Option<usize> {
        let mut found =
            self.connections.iter().enumerate().filter(|(_, c)| !c.gone && c.name.eq_ignore_ascii_case(name));
        if last { found.next_back() } else { found.next() }.map(|(i, _)| i)
    }

    /// `savePlayers()`: each player's file.
    pub fn save_players(&mut self) {
        for i in 0..self.connections.len() {
            let c = &self.connections[i];
            if !c.gone && !self.is_integrated() {
                let (id, name, li) = (c.id, c.name.clone(), self.level_index(c.dimension));
                self.save_player(li, id, &name);
            }
        }
    }

    /// Every level saved, as `save-all` does: `level.dat` and the chunks, written out before it returns.
    pub fn save_all_levels(&mut self) {
        for i in 0..self.levels.len() {
            self.share_with(i);
            let level = &mut self.levels[i];
            level.save(true, self.storage.as_deref_mut());
            level.cache.flush();
        }
    }

    /// The ticks a connection has to log in; b1.7.3's 600 unless changed (tests).
    pub fn set_login_timeout(&mut self, ticks: u32) {
        self.login_timeout = ticks;
    }

    /// Players logged in.
    pub fn player_count(&self) -> usize {
        self.connections.iter().filter(|c| !c.gone).count()
    }

    /// Connections still logging in.
    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }

    pub fn is_integrated(&self) -> bool {
        self.options.kind == ServerKind::Integrated
    }

    /// The level of a dimension.
    pub fn level_index(&self, dimension: i32) -> usize {
        dim_index(dimension).min(self.levels.len() - 1)
    }

    /// Runs ticks until `stop` is set, then saves and says goodbye to every player.
    pub fn run(mut self, stop: &AtomicBool) {
        tracing::info!("server started: world \"{}\", seed {}", self.options.settings.name, self.options.settings.seed);
        let mut next_tick = Instant::now();
        while !stop.load(Ordering::Acquire) && !self.stop_requested {
            let now = Instant::now();
            if now < next_tick && !self.all_players_sleeping() {
                std::thread::sleep(next_tick - now);
                continue;
            }
            if now > next_tick && now - next_tick > MAX_BEHIND {
                tracing::warn!("Can't keep up! Did the system time change, or is the server overloaded?");
                next_tick = now;
            }
            let started = Instant::now();
            self.tick();
            self.stats.record_tick(started.elapsed());
            next_tick += TICK;
        }
        self.stop();
    }

    /// `levels[0].allPlayersSleeping()`: the loop then ticks at once, so the night passes.
    fn all_players_sleeping(&self) -> bool {
        self.levels[0].level.all_players_sleeping()
    }

    /// Whether another game took the world, so that the server saves nothing more.
    pub fn level_conflict(&self) -> bool {
        self.level_conflict
    }

    /// Once a save has found the world taken by another game: singleplayer's client is told, and leaves the level
    /// for `LevelConflictScreen`, as b1.7.3's single-player game did on catching `LevelConflictException`; its
    /// server stops when the client leaves. The dedicated server's tick threw it in b1.7.3 and ticked no more: this
    /// one stops.
    fn check_level_conflict(&mut self) {
        if self.level_conflict || !self.levels.iter().any(|l| l.conflict) {
            return;
        }
        self.level_conflict = true;
        if self.is_integrated() {
            for c in self.connections.iter().filter(|c| !c.gone) {
                let _ = c.link.send(ClientboundPacket::LevelConflict);
            }
        } else {
            tracing::error!("Another game took the world; the server stops without saving it");
            self.request_stop();
        }
    }

    /// `stop()`: the players are saved and told, then the levels are saved (unless another game took the world).
    pub fn stop(&mut self) {
        tracing::info!("Stopping server");
        self.check_level_conflict();
        for i in 0..self.connections.len() {
            if !self.connections[i].gone {
                self.disconnect(i, "Server closed");
            }
        }
        for pending in &mut self.pending {
            pending.disconnect("Server closed");
        }
        if !self.level_conflict {
            self.save_levels(true);
        }
        if let Some(storage) = &mut self.storage {
            storage.close_all();
            storage.flush();
        }
        // Give the links their two seconds to say so before the process can end.
        let deadline = Instant::now() + Duration::from_secs(2);
        while self.connections.iter().any(|c| !c.link.is_closed()) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        tracing::info!("server stopped after {} ticks", self.tick_count);
    }

    /// `saveLevels()`: every level, its `level.dat` and chunks.
    pub fn save_levels(&mut self, force: bool) {
        tracing::info!("Saving chunks");
        for i in 0..self.levels.len() {
            // Singleplayer saved the level it had when it left the other.
            if self.is_integrated() && i != self.active {
                continue;
            }
            let level = &mut self.levels[i];
            level.save(force, self.storage.as_deref_mut());
            level.cache.flush();
        }
    }

    /// Singleplayer: the view follows what the client says it draws ([`pc_protocol::LocalServer::set_view_distance`]).
    pub fn follow_client_view(&mut self, chunks: Arc<AtomicI32>) {
        self.client_view = Some(chunks);
    }

    /// Singleplayer's view reaches one chunk past what its client draws, as the view is placed again only once the
    /// player has gone 8 blocks, and the renderer's sections once it has gone 4. b1.7.3's single-player game made
    /// every chunk its renderer asked for.
    fn follow_view(&mut self) {
        let Some(chunks) = self.client_view.as_ref().map(|c| c.load(Ordering::Acquire)) else { return };
        if chunks <= 0 {
            return;
        }
        let radius = chunks + 1;
        let mut works = Vec::new();
        {
            let mut hub = self.hub.lock();
            let Hub { players, view_maps, .. } = &mut *hub;
            for (d, map) in view_maps.iter_mut().enumerate() {
                if map.view_radius() != radius {
                    let mut work = ChunkWork::default();
                    map.set_view_radius(radius, players, &mut work);
                    works.push((d, work));
                }
            }
        }
        for (d, work) in works {
            let li = self.level_index(if d == 1 { -1 } else { 0 });
            if dim_index(self.levels[li].dimension()) == d {
                self.do_chunk_work(li, work);
            }
        }
    }

    /// One tick of the whole server.
    pub fn tick(&mut self) {
        self.tick_count += 1;
        self.follow_view();
        // b1.7.3's single-player game made its player right after `prepareLevel`, so its level never ticked without
        // one: singleplayer's server waits for its player, and holds still while the game is paused.
        let idle = self.is_integrated() && (self.paused || self.hub.lock().players.is_empty());
        if !idle {
            for i in 0..self.levels.len() {
                if self.runs(i) {
                    self.share_with(i);
                    self.tick_level(i);
                }
            }
        }
        self.tick_connections();
        {
            let mut hub = self.hub.lock();
            let hub = &mut *hub;
            for level in &mut self.levels {
                let d = dim_index(level.dimension());
                hub.view_maps[d].broadcast_changes(&hub.players, &mut level.level);
            }
        }
        self.sync_hub_positions();
        {
            let mut hub = self.hub.lock();
            let hub = &mut *hub;
            for level in &mut self.levels {
                let d = dim_index(level.dimension());
                hub.trackers[d].tick(&mut level.level, &hub.players);
            }
        }
        self.run_commands();
        self.check_level_conflict();

        if self.tick_count.is_multiple_of(20) {
            // PrimeCraft's keep-alive: b1.7.3's server meant to send one every second, but its counter never moved.
            for c in self.connections.iter().filter(|c| !c.gone) {
                let _ = c.link.send(ClientboundPacket::KeepAlive { id: self.tick_count as i64 });
            }
        }
        for pending in &self.pending {
            pending.flush();
        }
        self.pending.retain(|p| !p.is_done());
        for c in &self.connections {
            c.link.flush();
        }
        self.connections.retain(|c| !c.gone || !c.link.is_closed());
    }

    // WP11: for the test harness (WP21), which steps the integrated server on its own thread.
    /// The part of a tick that moves packets, for the test harness between ticks: the players' packets are read, then
    /// the blocks' changes are sent and every link is flushed. No level ticks, and the trackers wait for the tick.
    pub fn exchange(&mut self) {
        self.tick_connections();
        {
            let mut hub = self.hub.lock();
            let hub = &mut *hub;
            for level in &mut self.levels {
                let d = dim_index(level.dimension());
                hub.view_maps[d].broadcast_changes(&hub.players, &mut level.level);
            }
        }
        self.sync_hub_positions();
        for pending in &self.pending {
            pending.flush();
        }
        self.pending.retain(|p| !p.is_done());
        for c in &self.connections {
            c.link.flush();
        }
    }

    /// One level's part of the tick. Singleplayer's order: the entities, then the level, then the light. The
    /// server's: the time to its players every second, the level, the light, then the entities.
    fn tick_level(&mut self, i: usize) {
        let integrated = self.is_integrated();
        let storage = self.storage.as_deref_mut();
        let level = &mut self.levels[i];
        if integrated {
            if level.level.lightning_flash > 0 {
                level.level.lightning_flash -= 1;
            }
            level.level.tick_entities();
            // `setSpawnSettings(difficulty > 0, true)`; both stay off when the options turn spawning off (the
            // harness's `spawning off`).
            level.level.spawn_enemies = self.options.difficulty > 0 && self.options.spawn_monsters;
            level.level.spawn_friendlies = self.options.spawn_animals;
            level.tick(storage, &mut self.spawner);
            // WP11: b1.7.3's single-player level removed no animals with spawning off (the test harness's `spawning
            // off`): its spawn settings reached the spawner only. So the server's rule that removes animals as they
            // tick while `spawn_friendlies` is off never applies here.
            level.level.spawn_friendlies = true;
            if pc_core::randoms::is_exact() {
                // b1.7.3's single-player game: one pass of the light queue a tick.
                level.level.update_lights();
            } else {
                // The rest it lit as it drew the world; the server lights it all each tick.
                while level.level.update_lights() {}
            }
            if self.tick_count.is_multiple_of(20) {
                let packet = time_packet(&level.level);
                self.hub.lock().send_to_all_in(level.dimension(), packet);
            }
        } else {
            if self.tick_count.is_multiple_of(20) {
                let packet = time_packet(&level.level);
                self.hub.lock().send_to_all_in(level.dimension(), packet);
            }
            level.tick(storage, &mut self.spawner);
            while level.level.update_lights() {}
            level.level.tick_entities();
        }
        if level.cache.is_background() {
            level.cache.pump(&mut level.level);
        }
    }

    /// The players' places, for the view maps and trackers.
    fn sync_hub_positions(&mut self) {
        let mut hub = self.hub.lock();
        for p in &mut hub.players {
            let i = dim_index(p.dimension).min(self.levels.len() - 1);
            if let Some(e) = self.levels[i].level.entities.get(p.id) {
                let b = e.base();
                (p.x, p.y, p.z) = (b.x, b.y, b.z);
            }
        }
    }

    /// `connection.tick()`: new connections log in, then each player's packets are read.
    fn tick_connections(&mut self) {
        for link in self.incoming.try_iter() {
            self.pending.push(PendingConnection::with_timeout(link, self.login_timeout));
        }
        let mut logged_in = Vec::new();
        let (lists, extra) = (&self.lists, &mut self.login_check);
        // `login`: the lists first, then whatever else was asked for.
        let mut check = |r: &LoginRequest| match lists.as_ref().map(|l| l.check(r)) {
            Some(LoginVerdict::Refuse(reason)) => LoginVerdict::Refuse(reason),
            _ => extra.check(r),
        };
        for pending in &mut self.pending {
            if let Some(l) = pending.tick(&mut check) {
                logged_in.push(l);
            }
        }
        for l in logged_in {
            self.accept_login(l);
        }
        for i in 0..self.connections.len() {
            if !self.connections[i].gone {
                crate::player_packet_listener::handle_packets(self, i);
            }
        }
    }

    /// `PendingConnection.acceptLogin`: the player is made (or read), placed, welcomed and shown the world.
    fn accept_login(&mut self, logged_in: LoggedIn) {
        let LoggedIn { link, username } = logged_in;
        let link = Arc::new(link);
        if self.options.kind == ServerKind::Dedicated && self.player_count() >= self.options.max_players {
            let _ = link.send(ClientboundPacket::Disconnect { reason: "The server is full!".into() });
            link.close_after_flush();
            return;
        }
        // `login`: one of that name already on is kicked.
        if let Some(i) = self.connections.iter().position(|c| !c.gone && c.name.eq_ignore_ascii_case(&username)) {
            self.disconnect(i, "You logged in from another location");
        }
        let rules = self.options.rules;
        let li = 0;
        let mut player =
            ServerPlayer::new(&mut self.levels[li].level, &username, self.hub.clone(), link.clone(), rules);
        // `loadPlayer`: singleplayer's player is in `level.dat`; the server's in `players/<name>.dat`.
        if self.is_integrated() {
            let level = &mut self.levels[li];
            let tag = level.level_data.as_mut().and_then(|d| {
                let tag = d.get_loaded_player_tag().cloned();
                d.set_loaded_player_tag(None);
                tag
            });
            if let Some(tag) = tag {
                player.load_from_level_dat(&tag);
            }
        } else if let Some(tag) = self.player_io.as_ref().and_then(|io| io.load_player_tag(&username)) {
            pc_world::entity::Entity::as_entity_mut(&mut player).load(&tag);
        }
        let dimension = player.dimension;
        let li = self.level_index(dimension);
        self.share_with(li);
        tracing::info!(
            "{username} logged in with entity id {} at ({}, {}, {})",
            player.id.0,
            player.x,
            player.y,
            player.z
        );
        let id = player.id;
        let level = &mut self.levels[li];
        let spawn = level.level.get_shared_spawn_pos();
        let welcome = ClientboundPacket::Welcome {
            entity: id,
            seed: level.level.info.seed,
            dimension,
            level_time: level.level.get_time(),
            spawn,
        };
        let _ = link.send(welcome);
        let _ = link.send(ClientboundPacket::SetSpawnPosition { x: spawn.x, y: spawn.y, z: spawn.z });
        send_level_state(&link, &level.level);
        let _ = link.send(level.weather_packet());
        if !self.is_integrated() {
            self.hub.lock().send_to_all(ClientboundPacket::Chat { message: format!("§e{username} joined the game.") });
        }
        self.connections.push(Connection { id, name: username.clone(), link: link.clone(), dimension, gone: false });
        let op = self.is_integrated() || self.lists.as_ref().is_some_and(|l| l.is_op(&username));
        self.hub.lock().players.push(HubPlayer {
            id,
            name: username,
            dimension,
            link,
            x: player.x,
            y: player.y,
            z: player.z,
            x_view: 0.0,
            z_view: 0.0,
            unsent_chunks: Vec::new(),
            visible_chunks: Default::default(),
            op,
        });
        self.player_joined(li, player);
        self.send_near_chunks(li, id);
        let level = &mut self.levels[li];
        level.level.with_entity(id, |e, level| {
            if let Some(sp) = e.downcast_mut::<ServerPlayer>() {
                sp.set_position_here();
                sp.send(time_packet(level));
                sp.listen_to_inventory_menu(level);
            }
        });
        if self.is_integrated() && self.levels[li].level.is_new {
            // `if (level.isNew) level.forceSave()`.
            self.levels[li].level.is_new = false;
            self.levels[li].save(true, self.storage.as_deref_mut());
        }
    }

    /// Integrated only: the chunks round a player that has just come into a level go at once, before the client's
    /// next tick. b1.7.3's single-player game read them from the level the moment the player stood there; the
    /// client over a link ticks its player on the empty chunks it was told of (as b1.7.3's multiplayer client did),
    /// and would fall into the ground for the few ticks the first chunk takes to come.
    fn send_near_chunks(&mut self, li: usize, id: EntityId) {
        if !self.is_integrated() {
            return;
        }
        let level = &mut self.levels[li].level;
        let hub = self.hub.lock();
        let Some(p) = hub.players.iter().find(|p| p.id == id) else { return };
        let (xc, zc) = ((p.x as i32) >> 4, (p.z as i32) >> 4);
        let link = p.link.clone();
        drop(hub);
        let mut near = Vec::new();
        if let Some(p) = self.hub.lock().player_mut(id) {
            p.unsent_chunks.retain(|c| {
                let close = (c.x - xc).abs() <= 1 && (c.z - zc).abs() <= 1 && level.has_chunk(c.x, c.z);
                if close {
                    near.push(*c);
                }
                !close
            });
        }
        for pos in near {
            send_chunk(&link, level, pos);
        }
    }

    /// `playerJoined(player)`: its chunk made, pushed up out of blocks, into the level, and onto the view map.
    fn player_joined(&mut self, li: usize, mut player: ServerPlayer) {
        let level = &mut self.levels[li];
        ensure_at(&mut level.level, &mut level.cache, player.x as i32, player.z as i32);
        while !level.level.get_cubes(&player, &player.bb).is_empty() {
            let (x, y, z) = (player.x, player.y + 1.0, player.z);
            player.set_pos(x, y, z);
        }
        let id = player.id;
        let dimension = level.dimension();
        {
            let mut hub = self.hub.lock();
            if let Some(p) = hub.player_mut(id) {
                (p.x, p.y, p.z) = (player.x, player.y, player.z);
            }
        }
        level.level.add_entity(Box::new(player));
        // The rest of `EntityViewMap.addEntity` for a player: it is offered every entity tracked there.
        {
            let mut hub = self.hub.lock();
            let hub = &mut *hub;
            if let Some(viewer) = hub.players.iter().find(|p| p.id == id) {
                hub.trackers[dim_index(dimension)].show_all_to(&mut level.level, viewer);
            }
        }
        let mut work = ChunkWork::default();
        {
            let mut hub = self.hub.lock();
            let hub = &mut *hub;
            let d = dim_index(dimension);
            if let Some(p) = hub.players.iter_mut().find(|p| p.id == id) {
                hub.view_maps[d].add_player(p, &mut work);
            }
        }
        self.do_chunk_work(li, work);
    }

    /// Makes and drops what the view map asked for: in exact singleplayer the level's own reads make chunks, so the
    /// view map makes none (b1.7.3's single-player game had none).
    pub fn do_chunk_work(&mut self, li: usize, work: ChunkWork) {
        let exact_integrated = self.is_integrated() && !self.options.background;
        self.share_with(li);
        let level = &mut self.levels[li];
        for pos in work.create {
            if exact_integrated {
                continue;
            }
            level.cache.request(&mut level.level, pos.x, pos.z);
        }
        for pos in work.unload {
            level.cache.unload_later(&level.level, pos.x, pos.z);
        }
    }

    /// `playerMoved(player)`: the view map follows the player.
    pub fn player_moved(&mut self, li: usize, id: EntityId) {
        let Some(e) = self.levels[li].level.entities.get(id) else { return };
        let (x, y, z) = (e.base().x, e.base().y, e.base().z);
        let mut work = ChunkWork::default();
        {
            let mut hub = self.hub.lock();
            let hub = &mut *hub;
            let d = dim_index(self.levels[li].dimension());
            if let Some(p) = hub.players.iter_mut().find(|p| p.id == id) {
                (p.x, p.y, p.z) = (x, y, z);
                hub.view_maps[d].player_moved(p, &mut work);
            }
        }
        self.do_chunk_work(li, work);
    }

    /// `PlayerPacketListener.disconnect(reason)`: the player gets off and out of bed, is told, and leaves.
    pub fn disconnect(&mut self, i: usize, reason: &str) {
        let c = &self.connections[i];
        if c.gone {
            return;
        }
        let (id, li) = (c.id, self.level_index(c.dimension));
        self.levels[li].level.with_entity(id, |e, level| {
            if let Some(sp) = e.downcast_mut::<ServerPlayer>() {
                sp.leave_all(level);
            }
        });
        let c = &self.connections[i];
        let _ = c.link.send(ClientboundPacket::Disconnect { reason: reason.to_owned() });
        c.link.close_after_flush();
        self.player_left(i, reason);
    }

    /// `onDisconnect` and the end of `disconnect`: the others are told, and the player is saved and leaves.
    pub fn player_left(&mut self, i: usize, reason: &str) {
        if self.connections[i].gone {
            return;
        }
        self.connections[i].gone = true;
        let (id, name, dimension) = {
            let c = &self.connections[i];
            (c.id, c.name.clone(), c.dimension)
        };
        tracing::info!("{name} lost connection: {reason}");
        let li = self.level_index(dimension);
        self.share_with(li);
        if self.is_integrated() {
            // Singleplayer's quit: the world is saved with the player in it, and its tag kept for later saves.
            self.levels[li].keep_player_tag(id);
            self.levels[li].save(true, self.storage.as_deref_mut());
        } else {
            self.hub.lock().send_to_all(ClientboundPacket::Chat { message: format!("§e{name} left the game.") });
            self.save_player(li, id, &name);
        }
        // `playerLeft`: out of the level, the player list and the view map.
        self.levels[li].level.remove_entity(id);
        let mut work = ChunkWork::default();
        {
            let mut hub = self.hub.lock();
            let hub = &mut *hub;
            if let Some(at) = hub.player_index(id) {
                let mut p = hub.players.remove(at);
                hub.view_maps[dim_index(dimension)].remove_player(&mut p, &mut work);
            }
        }
        self.do_chunk_work(li, work);
    }

    /// `PlayerIO.save(player)`.
    fn save_player(&mut self, li: usize, id: EntityId, name: &str) {
        let Some(io) = &self.player_io else { return };
        let Some(e) = self.levels[li].level.entities.get(id) else { return };
        let mut tag = pc_nbt::CompoundTag::new();
        e.save_without_id(&mut tag);
        io.save(name, tag);
    }

    /// `ServerPlayers.respawn(player, dimension)`: a new player in the old one's place, at its bed or the spawn.
    pub fn respawn(&mut self, i: usize, dimension: i32) {
        let (id, old_dim) = (self.connections[i].id, self.connections[i].dimension);
        let old_li = self.level_index(old_dim);
        if self.levels[old_li].level.entities.get(id).is_none_or(|e| e.downcast_ref::<ServerPlayer>().is_none()) {
            return;
        }
        {
            let mut hub = self.hub.lock();
            let hub = &mut *hub;
            let d = dim_index(old_dim);
            if let Some(at) = hub.player_index(id) {
                hub.trackers[d].remove_viewer(&hub.players[at]);
                if let Some(old) = self.levels[old_li].level.entities.get(id) {
                    hub.trackers[d].remove_entity(old, &hub.players);
                }
                let mut p = hub.players.remove(at);
                let mut work = ChunkWork::default();
                hub.view_maps[d].remove_player(&mut p, &mut work);
                p.dimension = dimension;
                p.unsent_chunks.clear();
                hub.players.push(p);
            }
        }
        let Some(old) = self.levels[old_li].level.remove_entity_immediately(id) else { return };
        let Some(old) = old.downcast_ref::<ServerPlayer>() else { return };
        let respawn_pos = old.respawn_position;
        let li = self.level_index(dimension);
        if self.is_integrated() && old_li != li {
            // Singleplayer's death in the Nether went home first (`toggleDimension`): the Nether is saved, and its
            // level data comes along.
            self.levels[old_li].save(true, self.storage.as_deref_mut());
            let info = self.levels[old_li].level.info.clone();
            self.levels[li].level.info = info;
            self.levels[li].reset_weather();
        }
        self.share_with(li);
        if self.is_integrated() {
            self.active = li;
        }
        let level = &mut self.levels[li];
        if self.options.kind == ServerKind::Integrated {
            // `Minecraft.respawn`: singleplayer's level checked its spawn first.
            level.validate_spawn();
        }
        let mut player = ServerPlayer::respawned(old, &mut level.level);
        player.dimension = dimension;
        if let Some(pos) = respawn_pos {
            // `getBedRespawnPosition` made the four chunks round the bed first.
            for (x, z) in
                [(pos.x - 3, pos.z - 3), (pos.x + 3, pos.z - 3), (pos.x - 3, pos.z + 3), (pos.x + 3, pos.z + 3)]
            {
                ensure_at(&mut level.level, &mut level.cache, x, z);
            }
            match pc_world::entity::player::player::get_bed_respawn_position(&level.level, pos) {
                Some(bed) => {
                    player.move_to(bed.x as f64 + 0.5, bed.y as f64 + 0.1, bed.z as f64 + 0.5, 0.0, 0.0);
                    player.set_respawn_position(Some(pos));
                }
                None => player.send(ClientboundPacket::LevelNotice { notice: LevelNotice::BedNotValid }),
            }
        }
        ensure_at(&mut level.level, &mut level.cache, player.x as i32, player.z as i32);
        while !level.level.get_cubes(&player, &player.bb).is_empty() {
            let (x, y, z) = (player.x, player.y + 1.0, player.z);
            player.set_pos(x, y, z);
        }
        if self.options.kind == ServerKind::Integrated {
            // `prepareLevel("Respawning")`, round where the player now stands.
            level.prepare_area(player.x as i32, player.z as i32, &mut |_| {});
        }
        player.send(ClientboundPacket::Respawn { dimension });
        player.set_position_here();
        send_level_state(&player.link, &level.level);
        let _ = player.link.send(level.weather_packet());
        self.connections[i].dimension = dimension;
        let mut work = ChunkWork::default();
        {
            let mut hub = self.hub.lock();
            let hub = &mut *hub;
            if let Some(p) = hub.players.iter_mut().find(|p| p.id == id) {
                (p.x, p.y, p.z) = (player.x, player.y, player.z);
                hub.view_maps[dim_index(dimension)].add_player(p, &mut work);
            }
        }
        level.level.add_entity(Box::new(player));
        {
            let mut hub = self.hub.lock();
            let hub = &mut *hub;
            if let Some(viewer) = hub.players.iter().find(|p| p.id == id) {
                hub.trackers[dim_index(dimension)].show_all_to(&mut level.level, viewer);
            }
        }
        level.level.with_entity(id, |e, level| {
            if let Some(sp) = e.downcast_mut::<ServerPlayer>() {
                sp.listen_to_inventory_menu(level);
            }
        });
        self.do_chunk_work(li, work);
        self.send_near_chunks(li, id);
    }
}

impl MinecraftServer {
    /// `ServerPlayers.toggleDimension(player)`: through a portal, from the overworld to the Nether or back, at an
    /// eighth or eight times the place, into a portal the forcer finds or builds there.
    ///
    /// Singleplayer's (`Minecraft.toggleDimension`) saved the level it left, which stops while the player is away,
    /// and took the level data with it; it prepared the area round the player as on arriving in a world.
    pub fn toggle_dimension(&mut self, i: usize) {
        let integrated = self.is_integrated();
        if integrated {
            self.add_nether();
        }
        let (id, old_dim) = (self.connections[i].id, self.connections[i].dimension);
        let new_dim = if old_dim == -1 { 0 } else { -1 };
        let (old_li, new_li) = (self.level_index(old_dim), self.level_index(new_dim));
        if old_li == new_li {
            return;
        }
        self.share_with(old_li);
        let Some(mut e) = self.levels[old_li].level.remove_entity_immediately(id) else { return };
        let Some(player) = e.downcast_mut::<ServerPlayer>() else {
            self.levels[old_li].level.add_entity(e);
            return;
        };
        player.dimension = new_dim;
        player.send(ClientboundPacket::Respawn { dimension: new_dim });
        player.removed = false;
        let scale = 8.0;
        let (x, z) =
            if new_dim == -1 { (player.x / scale, player.z / scale) } else { (player.x * scale, player.z * scale) };
        let (y, y_rot, x_rot) = (player.y, player.y_rot, player.x_rot);
        player.move_to(x, y, z, y_rot, x_rot);
        if player.is_alive() {
            // `level.tick(player, false)` in the level it left: the old place becomes this one. (Java's also filed
            // the player in that level's chunk there; this level holds no player to file.)
            let b = player.base_mut();
            (b.x_old, b.y_old, b.z_old) = (b.x, b.y, b.z);
            (b.y_rot_o, b.x_rot_o) = (b.y_rot, b.x_rot);
        }
        let alive = player.is_alive();
        if integrated {
            // `setLevel`: the level left is saved, and the new one takes its level data.
            self.levels[old_li].save(true, self.storage.as_deref_mut());
            let info = self.levels[old_li].level.info.clone();
            let new_level = &mut self.levels[new_li];
            new_level.level.info = info;
            new_level.reset_weather();
            self.active = new_li;
        }
        self.connections[i].dimension = new_dim;
        let (mut work, mut old_work) = (ChunkWork::default(), ChunkWork::default());
        {
            let mut hub = self.hub.lock();
            let hub = &mut *hub;
            if let Some(p) = hub.players.iter_mut().find(|p| p.id == id) {
                p.dimension = new_dim;
                (p.x, p.y, p.z) = (x, y, z);
                // `updateViewMap`: off both view maps, onto the new one.
                hub.view_maps[0].remove_player(p, &mut old_work);
                hub.view_maps[1].remove_player(p, &mut old_work);
            }
        }
        // The chunks the player no longer sees in the level it left are let go there.
        self.do_chunk_work(old_li, old_work);
        self.share_with(new_li);
        if integrated {
            // `prepareLevel`, round where the player now stands.
            self.levels[new_li].prepare_area(x as i32, z as i32, &mut |_| {});
        }
        // A dead player went into no level in Java, to come back on respawning; here it waits in the new one.
        let level = &mut self.levels[new_li];
        level.level.add_entity(e);
        if alive {
            level.level.with_entity(id, |e, _| e.base_mut().move_to(x, y, z, y_rot, x_rot));
            level.level.tick_entity(id, false);
            // `createMissing` while the forcer looks: the chunks it reads are made, in the order it reads them.
            let (x0, z0, x1, z1) = PortalForcer::chunks_read(x, z);
            for cx in x0..=x1 {
                for cz in z0..=z1 {
                    ensure_at(&mut level.level, &mut level.cache, cx * 16, cz * 16);
                }
            }
            level.level.with_entity(id, |e, level| PortalForcer::new().force(level, e.base_mut()));
        }
        {
            let mut hub = self.hub.lock();
            let hub = &mut *hub;
            if let Some(p) = hub.players.iter_mut().find(|p| p.id == id) {
                hub.view_maps[dim_index(new_dim)].add_player(p, &mut work);
            }
            if let Some(viewer) = hub.players.iter().find(|p| p.id == id) {
                hub.trackers[dim_index(new_dim)].show_all_to(&mut level.level, viewer);
            }
        }
        let (px, pz) = level.level.entities.get(id).map_or((x, z), |e| (e.base().x, e.base().z));
        ensure_at(&mut level.level, &mut level.cache, px as i32, pz as i32);
        let weather = level.weather_packet();
        level.level.with_entity(id, |e, level| {
            if let Some(sp) = e.downcast_mut::<ServerPlayer>() {
                sp.set_position_here();
                send_level_state(&sp.link, level);
                let _ = sp.link.send(weather);
                // `refresh`: the inventory again, and the health.
                let items = sp.inventory_menu.as_ref().map(|m| m.get_items(&*sp, level)).unwrap_or_default();
                sp.refresh_container(0, &items);
                sp.reset_sent_health();
            }
        });
        self.do_chunk_work(new_li, work);
        self.send_near_chunks(new_li, id);
    }
}

/// `SetTimePacket`: the clock, with PrimeCraft's day speed and held time.
pub fn time_packet(level: &Level) -> ClientboundPacket {
    ClientboundPacket::SetTime {
        time: level.get_time(),
        tick_time: level.get_tick_time(),
        day_time_speed: level.day_time_speed,
        fixed_day_time: (level.fixed_day_time >= 0).then_some(level.fixed_day_time),
    }
}

/// `sendLevelState(player, level)`: the time, and the rain if it rains.
pub fn send_level_state(link: &ServerLink, level: &Level) {
    let _ = link.send(time_packet(level));
    if level.is_raining() {
        let _ = link.send(ClientboundPacket::LevelNotice { notice: LevelNotice::StartRaining });
    }
}

/// The chunk a block is in.
pub fn chunk_of(pos: BlockPos) -> ChunkPos {
    ChunkPos::new(pos.x >> 4, pos.z >> 4)
}
