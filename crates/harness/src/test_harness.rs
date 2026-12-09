//! Drives the game for automated testing (Java: `TestHarness`).
//!
//! The harness runs the game's loop itself: each frame its ticks, each one a client tick and then a server tick in
//! lockstep ([`crate::stepped_server`]), then the drawing, then the commands. Commands arrive from scripts and the
//! socket on other threads and run here, on the game thread, one at a time between frames.

use crate::args::ArgsContext;
use crate::command_registry::{CommandRegistry, execute};
use crate::harness_camera::HarnessCamera;
use crate::harness_command::Pending;
use crate::harness_config::HarnessConfig;
use crate::harness_exception::{HResult, HarnessException};
use crate::reply::{Reply, ReplySummary, Status};
use crate::stepped_server::SteppedServer;
use crossbeam_channel::{Receiver, RecvTimeoutError, Sender};
use parking_lot::Mutex;
use pc_client::Client;
use pc_core::EntityId;
use pc_protocol::WorldSettings;
use pc_server::server_player::ServerPlayer;
use pc_world::dimension::DimensionKind;
use pc_world::dimension::flat::FlatLayers;
use pc_world::entity::{Entity, EntityKind};
use pc_world::light::LightMode;
use std::cell::RefCell;
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Where another thread's command sends its lines as they come.
pub type SendSink = Box<dyn FnMut(&str) + Send>;

/// One command line from another thread, with where its output goes.
pub struct Request {
    line: String,
    sink: Option<SendSink>,
    done: Sender<ReplySummary>,
}

struct HandleState {
    aborted: AtomicBool,
    reason: Mutex<Option<String>>,
}

/// Sends commands to the game thread from any other thread.
#[derive(Clone)]
pub struct HarnessHandle {
    tx: Sender<Request>,
    rx: Receiver<Request>,
    state: Arc<HandleState>,
}

impl HarnessHandle {
    fn new() -> Self {
        let (tx, rx) = crossbeam_channel::unbounded();
        let state = HandleState { aborted: AtomicBool::new(false), reason: Mutex::new(None) };
        HarnessHandle { tx, rx, state: Arc::new(state) }
    }

    /// Runs a command line on the game thread and waits for it to finish, its lines going to `sink` as they come.
    pub fn submit(&self, line: &str, sink: Option<SendSink>) -> ReplySummary {
        if self.is_aborted() {
            return ReplySummary::error("the harness has stopped");
        }
        let (done, finished) = crossbeam_channel::bounded(1);
        if self.tx.send(Request { line: line.to_string(), sink, done }).is_err() {
            return ReplySummary::error("the harness has stopped");
        }
        loop {
            match finished.recv_timeout(Duration::from_millis(250)) {
                Ok(reply) => return reply,
                Err(RecvTimeoutError::Timeout) if !self.is_aborted() => {}
                Err(_) => {
                    let reason = self.state.reason.lock().clone();
                    return ReplySummary::error(reason.unwrap_or_else(|| "the harness has stopped".into()));
                }
            }
        }
    }

    pub fn is_aborted(&self) -> bool {
        self.state.aborted.load(Ordering::Acquire)
    }

    /// Fails everything queued or running, for when the game dies.
    pub fn abort(&self, reason: &str) {
        *self.state.reason.lock() = Some(reason.to_string());
        self.state.aborted.store(true, Ordering::Release);
        while let Ok(r) = self.rx.try_recv() {
            let _ = r.done.send(ReplySummary::error(reason));
        }
    }
}

/// The command being run, and the part of it that waits.
struct Current {
    line: String,
    reply: Reply,
    done: Sender<ReplySummary>,
    pending: Option<Box<dyn Pending>>,
}

/// Where a pinned entity is held.
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub y_rot: f32,
    pub x_rot: f32,
    pub body_rot: f32,
}

impl Pose {
    pub fn of(e: &dyn Entity) -> Pose {
        let b = e.base();
        let body_rot = e.as_mob().map_or(b.y_rot, |m| m.mob().y_body_rot);
        Pose { x: b.x, y: b.y, z: b.z, y_rot: b.y_rot, x_rot: b.x_rot, body_rot }
    }
}

pub struct TestHarness {
    pub client: Client,
    pub server: SteppedServer,
    pub config: HarnessConfig,
    pub commands: CommandRegistry,
    handle: HarnessHandle,
    current: Option<Current>,
    variables: HashMap<String, String>,
    /// Frames drawn and game ticks run since startup.
    pub frames: u64,
    pub ticks: u64,
    pub world_frozen: bool,
    pub step_ticks: i32,
    pub mob_spawning: bool,
    /// While set (the default), the sky and daylight hold at `frozen_day_time`; the world clock runs on regardless.
    pub time_frozen: bool,
    pub frozen_day_time: i64,
    pub toasts: bool,
    origin: [i32; 3],
    /// How the current world's overworld is made, so coming back from the Nether keeps it.
    world_flat: bool,
    world_layers: String,
    /// When set, the GUI sees the mouse at (`mouse_x`, `mouse_y`) in GUI coordinates instead of the real pointer.
    pub mouse_override: bool,
    /// When set, no clouds are drawn, so they cannot hide anything built up through their height.
    pub clouds_hidden: bool,
    pub mouse_x: i32,
    pub mouse_y: i32,
    /// Entities held still, in the order they were pinned.
    pinned: Vec<(EntityId, Pose)>,
    /// The last image read or loaded (`@last`), and its file.
    pub last_image: Option<pc_assets::RgbaImage>,
    pub last_image_file: Option<PathBuf>,
    /// Screenshots taken, for naming unnamed ones.
    pub screenshots: u32,
    exit_code: i32,
    last_frame_end: Instant,
    /// The folder of the script whose line is running, for resolving relative paths in nested `run` commands.
    pub current_script_dir: Option<PathBuf>,
    /// Whether the harness draws into the offscreen target rather than a window.
    offscreen: bool,
    /// The free camera is the view, not the player's eyes.
    camera_detached: bool,
    /// The terrain's chunk builds: this second's so far, the last whole second's, and when this second began.
    chunk_updates: (u32, u32, Instant),
    /// The block the harness digs, shared with the client's dig hook.
    mining: Rc<RefCell<Mining>>,
    /// The options as the harness set them up at start-up, for `reset`.
    startup_options: Vec<(&'static str, String)>,
    /// Whether the player's client has said where it stands since the world opened (`stand_player`).
    player_moved: bool,
}

/// The harness's dig: the block and face, ticks dug, and ticks left before it holds (-1: until it breaks).
#[derive(Default)]
pub struct Mining {
    target: Option<[i32; 4]>,
    ticks: i32,
    left: i32,
}

/// `tickMining()`: called by the game each tick in place of reading the attack button; true while the harness digs.
fn tick_mining(
    state: &RefCell<Mining>,
    play: &mut pc_client::game::play::Play,
    frame: &mut dyn pc_client::game::play::TickFrame,
) -> bool {
    let mut m = state.borrow_mut();
    let Some([x, y, z, face]) = m.target else { return false };
    if play.level.is_none() || play.player.is_none() || play.screen.is_some() {
        m.target = None;
        if let Some(gm) = &mut play.game_mode {
            gm.stop_destroy_block();
        }
        return false;
    }
    if play.level.as_ref().is_some_and(|cl| cl.level.get_tile(x, y, z) == 0) {
        m.target = None;
        if let Some(gm) = &mut play.game_mode {
            gm.stop_destroy_block();
        }
        return true;
    }
    if m.left == 0 {
        return true;
    }
    play.with_game_mode(|gm, ctx| gm.continue_destroy_block(ctx, x, y, z, face));
    let ctx = frame.particle_context();
    if let (Some(cl), Some(particles), Some(atlas)) = (&play.level, &mut play.particles, ctx.block_atlas) {
        particles.crack(&cl.level, atlas, ctx.mesh, x, y, z, face, None);
    }
    m.ticks += 1;
    if m.ticks % 5 == 0 {
        play.with_player(|p, _| p.swing());
    }
    if m.left > 0 {
        m.left -= 1;
    }
    true
}

impl TestHarness {
    /// The harness over a started client, whose launcher is `server`'s.
    pub fn new(client: Client, server: SteppedServer, config: HarnessConfig, offscreen: bool) -> Self {
        let mut commands = CommandRegistry::new();
        crate::register_all(&mut commands);
        TestHarness {
            client,
            server,
            config,
            commands,
            handle: HarnessHandle::new(),
            current: None,
            variables: HashMap::new(),
            frames: 0,
            ticks: 0,
            world_frozen: false,
            step_ticks: 0,
            mob_spawning: false,
            time_frozen: true,
            frozen_day_time: 6000,
            toasts: false,
            origin: [0; 3],
            world_flat: false,
            world_layers: String::new(),
            mouse_override: false,
            clouds_hidden: false,
            mouse_x: 0,
            mouse_y: 0,
            pinned: Vec::new(),
            last_image: None,
            last_image_file: None,
            screenshots: 0,
            exit_code: 0,
            last_frame_end: Instant::now(),
            current_script_dir: None,
            offscreen,
            camera_detached: false,
            chunk_updates: (0, 0, Instant::now()),
            mining: Rc::new(RefCell::new(Mining::default())),
            startup_options: Vec::new(),
            player_moved: false,
        }
    }

    /// Sends commands to the game thread from other threads.
    pub fn handle(&self) -> HarnessHandle {
        self.handle.clone()
    }

    // ---------------------------------------------------------------- hooks

    /// At the end of game start-up: the harness's options, then the world (or the title screen).
    pub fn on_startup(&mut self) -> HResult<()> {
        let options = &mut self.client.play.options;
        options.music = 0.0;
        options.sound = 0.0;
        options.fps_limit = 0;
        // Frames are shown as soon as they are drawn, not at the screen's refresh: benches time the game, not the
        // screen.
        options.vsync = false;
        // Normal difficulty: peaceful would delete every hostile mob the moment it is spawned.
        options.difficulty = 2;
        // Pictures are taken in the game's own look: the default brightness, with bloom.
        options.gamma = 0.0;
        options.bloom = true;
        options.save();
        self.startup_options = crate::camera_commands::option_values(&self.client.play.options);
        if self.config.create_world {
            let c = &self.config;
            let (name, seed, flat, layers) = (c.world_name.clone(), c.seed, c.flat, c.flat_layers.clone());
            self.create_world(&name, seed, flat, &layers, !self.config.keep_world)?;
        } else {
            self.client.play.open_title_screen();
        }
        Ok(())
    }

    /// One pass of the game's loop: the ticks that are due, each in lockstep with the server, the drawing, then the
    /// commands.
    pub fn frame(&mut self) {
        if !self.client.begin_frame() {
            return;
        }
        if self.is_world_frozen() {
            // A world held still by the harness is drawn exactly as of its last tick, so frames repeat.
            self.client.timer.a = 1.0;
        }
        self.begin_frame();
        for _ in 0..self.client.timer.ticks {
            self.tick();
        }
        // The frame's one pass of the light queue (`Minecraft.java:526`), on the server's level, which is b1.7.3's
        // single-player level; the client's draws its own in `finish_frame`. A frozen world drains too.
        let _ = self.with_server_level(|l| l.update_lights());
        self.client.finish_frame();
        self.end_frame();
    }

    /// At the start of every frame, before ticks and drawing.
    fn begin_frame(&mut self) {
        let view = &mut self.client.play.harness_view;
        view.hide_clouds = self.clouds_hidden;
        view.gui_mouse = self.mouse_override.then_some((self.mouse_x, self.mouse_y));
        view.hide_toasts = !self.toasts;
        self.apply_day_time();
        if self.world_frozen {
            self.show_server_entities();
        }
    }

    /// While the world is held still or stepped, puts the client's copy of each entity where the server's is (now and
    /// last tick), facing as it does. b1.7.3's single-player game drew the one entity there was. Here the client hears
    /// of a new entity a tick after the server made it, and of its moves only every few ticks, so a stepped picture
    /// would show a falling block or a walking mob short of where the world has it.
    fn show_server_entities(&mut self) {
        let Some(player) = self.client.play.player else { return };
        let Ok(places) = self.with_server_level(|l| {
            let mut places = Vec::new();
            for &id in &l.entities.order {
                if let Some(e) = l.entities.get(id).filter(|_| id != player) {
                    places.push((id, EntityPlace::of(e)));
                }
            }
            places
        }) else {
            return;
        };
        let Some(cl) = &mut self.client.play.level else { return };
        for (id, place) in places {
            if let Some(e) = cl.level.entities.get_mut(id) {
                place.put(e);
            }
        }
    }

    /// One game tick: the client's, then the server's, then the harness's own.
    pub fn tick(&mut self) {
        let frozen = self.is_world_frozen();
        self.client.play.frozen = frozen;
        self.client.tick();
        self.server.tick(frozen, self.client.play.pause, self.mob_spawning);
        if frozen {
            // b1.7.3's renderer made every chunk it drew, frozen or not; a still player asks the server for none.
            self.server.send_all_chunks();
            // Digging went on in a frozen world: the single-player game timed it on the client, in its game mode's
            // tick. The server times it in its player's tick, which a paused server skips; so that tick's dig timer
            // runs here.
            let _ = self.with_server_player(|sp, level| {
                let mut gm = std::mem::take(&mut sp.game_mode);
                gm.tick(sp, level);
                sp.game_mode = gm;
            });
        }
        self.on_tick();
    }

    /// At the end of every game tick.
    fn on_tick(&mut self) {
        self.ticks += 1;
        if self.client.play.level.is_some() {
            self.apply_day_time();
            if self.world_frozen && self.step_ticks > 0 {
                self.step_ticks -= 1;
            }
            self.apply_pins();
        }
    }

    /// After every frame has been drawn: run commands, then idle until the next frame is due.
    fn end_frame(&mut self) {
        self.frames += 1;
        self.count_chunk_updates();
        self.run_commands();
        let busy = !self.handle.rx.is_empty()
            || self.current.as_ref().is_some_and(|c| c.pending.as_ref().is_some_and(|p| p.busy()));
        if !busy {
            let due = self.last_frame_end + Duration::from_nanos(1_000_000_000 / self.config.idle_fps.max(1) as u64);
            let now = Instant::now();
            if due > now {
                std::thread::sleep(due - now);
            }
        }
        self.last_frame_end = Instant::now();
    }

    fn count_chunk_updates(&mut self) {
        let built = self.client.drawing_mut().renderer.terrain_mut().take_updates();
        self.chunk_updates.0 += built;
        if self.chunk_updates.2.elapsed() >= Duration::from_secs(1) {
            self.chunk_updates = (0, self.chunk_updates.0, Instant::now());
        }
    }

    /// The terrain's chunk builds in the last whole second (`TerrainRenderer.updates`).
    pub fn chunk_updates_last_second(&self) -> u32 {
        self.chunk_updates.1
    }

    /// Whether the world skips its ticks this tick.
    pub fn is_world_frozen(&self) -> bool {
        self.world_frozen && self.step_ticks <= 0
    }

    /// Whether the game draws into the offscreen target rather than a window.
    pub fn is_offscreen(&self) -> bool {
        self.offscreen
    }

    pub fn exit_code(&self) -> i32 {
        self.exit_code
    }

    pub fn set_exit_code(&mut self, code: i32) {
        self.exit_code = code;
    }

    // ---------------------------------------------------------------- command queue

    /// Runs one command line here and now, outside the queue: for tests and for start-up.
    pub fn run_line(&mut self, line: &str) -> ReplySummary {
        let mut reply = Reply::buffered();
        let mut pending = match run_guarded(|| execute(self, line, &mut reply)) {
            Ok(p) => p,
            Err(e) => {
                reply.error(e.0);
                None
            }
        };
        while let Some(mut p) = pending.take() {
            self.frame_without_commands();
            match run_guarded(|| p.poll(self, &mut reply)) {
                Ok(true) => {}
                Ok(false) => pending = Some(p),
                Err(e) => reply.error(e.0),
            }
        }
        reply.summary()
    }

    /// A frame that runs no queued commands: for [`TestHarness::run_line`].
    fn frame_without_commands(&mut self) {
        if !self.client.begin_frame() {
            return;
        }
        if self.is_world_frozen() {
            self.client.timer.a = 1.0;
        }
        self.begin_frame();
        for _ in 0..self.client.timer.ticks {
            self.tick();
        }
        // The frame's one pass of the light queue (`Minecraft.java:526`), on the server's level, which is b1.7.3's
        // single-player level; the client's draws its own in `finish_frame`. A frozen world drains too.
        let _ = self.with_server_level(|l| l.update_lights());
        self.client.finish_frame();
        self.frames += 1;
    }

    fn run_commands(&mut self) {
        let deadline = Instant::now() + Duration::from_millis(30);
        let mut polled = false;
        while !self.handle.is_aborted() {
            if let Some(mut pending) = self.current.as_mut().and_then(|c| c.pending.take()) {
                if polled {
                    self.current.as_mut().expect("running").pending = Some(pending);
                    return;
                }
                polled = true;
                let mut reply =
                    std::mem::replace(&mut self.current.as_mut().expect("running").reply, Reply::buffered());
                let done = match run_guarded(|| pending.poll(self, &mut reply)) {
                    Ok(done) => done,
                    Err(e) => {
                        reply.error(e.0);
                        true
                    }
                };
                let current = self.current.as_mut().expect("running");
                current.reply = reply;
                if !done {
                    current.pending = Some(pending);
                    return;
                }
                self.complete();
            }
            if Instant::now() > deadline {
                return;
            }
            let Ok(next) = self.handle.rx.try_recv() else { return };
            let sink = next.sink.map(|s| s as Box<dyn FnMut(&str)>);
            let mut reply = Reply::new(sink);
            let pending = match run_guarded(|| execute(self, &next.line, &mut reply)) {
                Ok(p) => p,
                Err(e) => {
                    reply.error(e.0);
                    None
                }
            };
            let waits = pending.is_some();
            self.current = Some(Current { line: next.line, reply, done: next.done, pending });
            if waits {
                // A command that has to wait gets its first poll after the next frame, so it sees its own effects
                // drawn.
                return;
            }
            self.complete();
        }
    }

    fn complete(&mut self) {
        let Some(c) = self.current.take() else { return };
        if c.reply.status() != Status::Ok {
            println!("[harness] {} -> {}", c.line, &c.reply.terminator()[4..]);
        }
        let _ = c.done.send(c.reply.summary());
    }

    // ---------------------------------------------------------------- world

    /// Opens a world, by default deleting any previous one of that name so every run starts the same.
    pub fn create_world(&mut self, name: &str, seed: i64, flat: bool, layers: &str, fresh: bool) -> HResult<()> {
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
            return Err(HarnessException::new("World names may only use letters, digits, - and _"));
        }
        let kind = if flat {
            let layers =
                FlatLayers::parse(layers).map_err(|e| HarnessException(format!("Bad flat layers '{layers}': {e}")))?;
            DimensionKind::Flat(layers)
        } else {
            DimensionKind::Normal
        };
        self.pinned.clear();
        self.camera_to_player();
        if self.client.play.level.is_some() || self.client.play.connection.is_some() {
            self.client.play.leave_level(false);
        }
        // The old world's server saves it and lets go of its files first (Windows will not delete open files).
        self.server.stop();
        let dir = self.config.game_dir.join("saves").join(name);
        if fresh && dir.exists() {
            let _ = std::fs::remove_dir_all(&dir);
            if dir.exists() {
                // With no world loaded this shows the title screen rather than nothing at all.
                self.client.play.open_screen(None);
                return Err(HarnessException(format!(
                    "Cannot delete the old world in {}; is something else using its files?",
                    dir.display()
                )));
            }
        }
        self.player_moved = false;
        self.world_flat = flat;
        self.world_layers = layers.to_string();
        let settings = WorldSettings {
            name: name.to_string(),
            level_name: Some(name.to_string()),
            seed,
            username: self.config.user_name.clone(),
            start_time: 0,
        };
        self.server.set_overworld(kind);
        let opened = self.client.open_level(&settings);
        self.server.set_overworld(DimensionKind::Normal);
        opened.map_err(|e| HarnessException(format!("The world {name} could not be opened: {e}")))?;
        self.client.play.open_screen(None);
        self.join()?;
        // Clouds drift with the renderer's own tick count; starting it over makes every fresh world look the same.
        self.client.drawing_mut().game_renderer.atmosphere.reset_cloud_drift();
        let is_new = self.server.get().is_some_and(|s| s.levels[0].level.is_new);
        if is_new || fresh {
            self.set_time(6000);
            // The game drops a new player in from a block up; stand it on the ground so the origin is ground level.
            let (x, z) = self.client.play.player_ref().map(|p| (p.x, p.z)).unwrap_or_default();
            let ground = self.with_server_level(|l| l.get_top_solid_block(x.floor() as i32, z.floor() as i32))?;
            // A new single-player player faced -180 (`GameMode.initPlayer`); the server's has no such turn.
            self.teleport_player(x, ground as f64, z, -180.0, 0.0)?;
            self.with_both_players(|p| p.base_mut().on_ground = true)?;
        }
        // Hold the sky where this world's clock is now: noon for a new world.
        self.frozen_day_time = self.with_server_level(|l| l.get_time())?;
        self.set_weather(false, false);
        self.apply_day_time();
        self.set_origin_to_player();
        self.variables.insert("world".into(), name.into());
        self.restart_animations();
        Ok(())
    }

    /// Waits for the client to be let in and given the chunk it stands in, letting packets through both ways.
    pub fn join(&mut self) -> HResult<()> {
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            self.server.exchange();
            self.server.send_all_chunks();
            self.client.play.tick_connection();
            self.client.play.take_level_changes();
            self.client.play.take_player_events();
            let placed = self.client.play.connection.as_ref().is_some_and(|c| c.is_started());
            if self.client.is_joined() && placed && self.player_chunk_loaded() {
                // b1.7.3's single-player player was placed, not moved. The client answers its placement with a move,
                // which the server would take with a tick of the player's physics (`handleMovePlayer`'s `doTick`):
                // that answer is left unread, and the placement counted as answered.
                if let Some(s) = self.server.get() {
                    for c in s.connections.iter().filter(|c| !c.gone) {
                        while let Ok(Some(_)) = c.link.try_recv() {}
                    }
                }
                let _ = self.with_server_player(|sp, _| {
                    sp.moves.position_accepted = true;
                    (sp.moves.x_last, sp.moves.y_last, sp.moves.z_last) = (sp.x, sp.y, sp.z);
                });
                // The client added its player before the player's chunk came, so the player is in no chunk, and
                // `tick(entity, actual)` would skip its next tick. The single-player player was always in its chunk:
                // `level.tick(player, false)` puts it there without a tick.
                if let (Some(id), Some(cl)) = (self.client.play.player, &mut self.client.play.level) {
                    cl.level.tick_entity(id, false);
                }
                self.server.exchange();
                return Ok(());
            }
            if Instant::now() > deadline {
                return Err(HarnessException::new("The server never let the player in"));
            }
            if !self.server.is_running() {
                return Err(HarnessException::new("The world's server stopped"));
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn player_chunk_loaded(&self) -> bool {
        let Some(p) = self.client.play.player_ref() else { return false };
        let (x, z) = (p.x.floor() as i32, p.z.floor() as i32);
        self.client.play.level.as_ref().is_some_and(|cl| cl.level.has_chunk(x >> 4, z >> 4))
    }

    /// Lets packets through both ways once, between ticks: the server reads what the client sent and sends what
    /// changed, with every chunk it has ready; the client reads it all. The server's light is worked out first, as
    /// b1.7.3's server did before it sent changed blocks: a chunk's worth of changes goes with the chunk's light, which
    /// the client takes as it comes. Exact runs leave it to the points their light is drained at (WP24).
    pub fn exchange(&mut self) {
        let _ = self.with_server_level(|l| {
            if l.light_engine().mode() != LightMode::B173 {
                l.update_lights();
            }
        });
        self.server.exchange();
        self.server.send_all_chunks();
        self.client.play.tick_connection();
        self.client.play.take_level_changes();
        // What the packets asked of the player (a menu opened, closed), as its tick would see to.
        self.client.play.take_player_events();
        self.server.exchange();
    }

    /// Starts the animated textures over from the same frame, so that what a frozen world shows does not depend on
    /// how many ticks went by before it froze.
    pub fn restart_animations(&mut self) {
        let world = self.client.play.animation_world();
        let context = pc_render::ptexture::AnimationContext { world };
        self.client.drawing_mut().textures.reset_animations(0, &context);
    }

    /// Puts everything back as the harness started.
    pub fn reset(&mut self) -> HResult<()> {
        self.stop_mining();
        self.client.play.with_player(|p, _| p.release_all_keys());
        self.mouse_override = false;
        self.clouds_hidden = false;
        self.client.drawing_mut().game_renderer.atmosphere.clear_forced();
        self.world_frozen = false;
        self.step_ticks = 0;
        self.time_frozen = true;
        self.mob_spawning = false;
        self.toasts = false;
        self.client.drawing_mut().game_renderer.fov_override = 0.0;
        self.client.drawing_mut().renderer.terrain_mut().hold_fades(false);
        let options = &mut self.client.play.options;
        options.hide_gui = false;
        options.third_person_view = false;
        options.render_debug = false;
        let startup = self.startup_options.clone();
        crate::camera_commands::restore_options(self, &startup)?;
        if self.client.play.width != self.config.width || self.client.play.height != self.config.height {
            let (w, h) = (self.config.width, self.config.height);
            self.set_resolution(w, h)?;
        }
        self.client.play.gui.clear_messages();
        self.variables.clear();
        self.last_image = None;
        self.last_image_file = None;
        if self.config.create_world {
            let c = &self.config;
            let (name, seed, flat, layers) = (c.world_name.clone(), c.seed, c.flat, c.flat_layers.clone());
            self.create_world(&name, seed, flat, &layers, true)
        } else {
            self.pinned.clear();
            self.camera_to_player();
            if self.client.play.level.is_some() || self.client.play.connection.is_some() {
                self.client.play.leave_level(false);
            }
            self.server.stop();
            self.client.play.open_title_screen();
            Ok(())
        }
    }

    /// The time of day being shown: the held one while time is frozen, otherwise the world clock.
    pub fn get_day_time(&self) -> i64 {
        if self.time_frozen {
            self.frozen_day_time
        } else {
            self.server.get().map_or(0, |s| s.levels[self.level_index_of(&s)].level.get_time())
        }
    }

    /// Puts the held time of day (or none) on the levels, the server's and the client's.
    pub fn apply_day_time(&mut self) {
        let fixed = if self.time_frozen { self.frozen_day_time } else { -1 };
        if let Some(mut s) = self.server.get() {
            for level in &mut s.levels {
                if level.level.fixed_day_time != fixed {
                    level.level.fixed_day_time = fixed;
                    level.update_sky_darken();
                }
            }
        }
        if let Some(cl) = &mut self.client.play.level
            && cl.level.fixed_day_time != fixed
        {
            cl.level.fixed_day_time = fixed;
            cl.level.sky_darken = pc_client::level::sky_darken(&cl.level, 1.0);
        }
    }

    /// Sets the world clock on both sides.
    pub fn set_time(&mut self, time: i64) {
        if let Some(mut s) = self.server.get() {
            for level in &mut s.levels {
                level.level.set_time(time);
                level.update_sky_darken();
            }
        }
        if let Some(cl) = &mut self.client.play.level {
            cl.level.set_time(time);
            cl.level.sky_darken = pc_client::level::sky_darken(&cl.level, 1.0);
        }
    }

    /// Sets the weather, long enough that it never changes on its own during a run.
    pub fn set_weather(&mut self, rain: bool, thunder: bool) {
        let (r, t) = (if rain { 1.0 } else { 0.0 }, if thunder { 1.0 } else { 0.0 });
        if let Some(mut s) = self.server.get() {
            for level in &mut s.levels {
                let info = &mut level.level.info;
                info.raining = rain;
                info.thundering = thunder;
                info.rain_time = 1_000_000_000;
                info.thunder_time = 1_000_000_000;
                level.level.set_rain_level(r);
                level.level.set_thunder_level(t);
                level.update_sky_darken();
            }
        }
        if let Some(cl) = &mut self.client.play.level {
            cl.level.set_rain_level(r);
            cl.level.set_thunder_level(t);
            cl.level.sky_darken = pc_client::level::sky_darken(&cl.level, 1.0);
        }
    }

    /// Whether the current world's overworld is flat, and its layers.
    pub fn world_flat(&self) -> (bool, &str) {
        (self.world_flat, &self.world_layers)
    }

    // ---------------------------------------------------------------- the level and the player

    /// The level the player is in, on the server: its index.
    pub fn level_index_of(&self, s: &pc_server::MinecraftServer) -> usize {
        let dimension = s.connections.iter().find(|c| !c.gone).map_or(0, |c| c.dimension);
        s.level_index(dimension)
    }

    /// Fails unless a world is loaded.
    pub fn require_level(&self) -> HResult<()> {
        if self.client.play.level.is_none() || !self.server.is_running() {
            return Err(HarnessException::new("No world is loaded; use 'world new'"));
        }
        Ok(())
    }

    /// The player's id (the same on both sides).
    pub fn player_id(&self) -> HResult<EntityId> {
        self.require_level()?;
        self.client.play.player.ok_or_else(|| HarnessException::new("There is no player"))
    }

    /// Runs `f` on the server's level the player is in: the truth.
    pub fn with_server_level<R>(&self, f: impl FnOnce(&mut pc_world::level::Level) -> R) -> HResult<R> {
        self.require_level()?;
        let mut s = self.server.get().ok_or_else(|| HarnessException::new("No world is loaded; use 'world new'"))?;
        let i = self.level_index_of(&s);
        Ok(f(&mut s.levels[i].level))
    }

    /// Runs `f` on the player as each side has it: the server's, then the client's.
    pub fn with_both_players(&mut self, mut f: impl FnMut(&mut dyn Entity)) -> HResult<()> {
        let id = self.player_id()?;
        self.with_server_level(|l| l.with_entity(id, |e, _| f(e)))?;
        self.client.play.with_player(|p, _| f(p));
        Ok(())
    }

    /// Puts the player at a feet position and facing, with no interpolation from where it was: on the server, which
    /// tells the client, and on the client at once.
    pub fn teleport_player(&mut self, x: f64, feet_y: f64, z: f64, yaw: f32, pitch: f32) -> HResult<()> {
        let id = self.player_id()?;
        // Both sides at once, as b1.7.3's single-player teleport was: no packet goes, so the server's player takes no
        // move (and no tick of its physics) from its client's answer; it counts the place as its client's.
        self.with_server_level(|l| {
            l.with_entity(id, |e, _| {
                teleport(e, x, feet_y, z, yaw, pitch);
                if let Some(sp) = e.downcast_mut::<pc_server::server_player::ServerPlayer>() {
                    sp.moves.position_accepted = true;
                    (sp.moves.x_last, sp.moves.y_last, sp.moves.z_last) = (sp.x, sp.y, sp.z);
                }
            })
        })?;
        self.client.play.with_player(|p, _| teleport(p, x, feet_y, z, yaw, pitch));
        Ok(())
    }

    /// The player's client says it stands where it is, as a still `LocalPlayer` does each tick (for `tickbench`,
    /// whose ticks run no client): on the ground after its first move.
    pub fn stand_player(&mut self) {
        let on_ground = self.player_moved;
        self.player_moved = true;
        if let Some(link) = self.client.play.link() {
            let _ = link.send(pc_protocol::ServerboundPacket::MovePlayer { pos: None, rot: None, on_ground });
        }
    }

    /// Runs `f` on the server's level the player is in, with its chunk cache and players.
    pub fn with_server_level_full<R>(
        &self,
        f: impl FnOnce(&mut pc_server::server_level::ServerLevel) -> R,
    ) -> HResult<R> {
        self.require_level()?;
        let mut s = self.server.get().ok_or_else(|| HarnessException::new("No world is loaded; use 'world new'"))?;
        let i = self.level_index_of(&s);
        Ok(f(&mut s.levels[i]))
    }

    /// Runs `f` on the server's player, taken out of its level for the time, with the level.
    pub fn with_server_player<R>(
        &self,
        f: impl FnOnce(&mut ServerPlayer, &mut pc_world::level::Level) -> R,
    ) -> HResult<R> {
        let id = self.player_id()?;
        self.with_server_level(|l| {
            let mut e = l.entities.take(id)?;
            let r = e.downcast_mut::<ServerPlayer>().map(|sp| f(sp, l));
            l.entities.put_back(e);
            r
        })?
        .ok_or_else(|| HarnessException::new("There is no player"))
    }

    /// Runs `f` on an entity of the server's level (taken out of it for the time) with the level.
    pub fn with_server_entity<R>(
        &self,
        id: EntityId,
        f: impl FnOnce(&mut dyn Entity, &mut pc_world::level::Level) -> R,
    ) -> HResult<R> {
        self.with_server_level(|l| {
            if l.entities.get(id).is_some() {
                return l.with_entity(id, f);
            }
            // A bolt of lightning lives outside the arena.
            let i = l.level_entities.iter().position(|e| e.base().id == id)?;
            let mut e = l.level_entities.remove(i);
            let r = f(&mut *e, l);
            l.level_entities.insert(i, e);
            Some(r)
        })?
        .ok_or_else(|| HarnessException(format!("No entity #{} in this world", id.0)))
    }

    /// Reads an entity: the player the harness drives as its client has it (its place is the client's to say), any
    /// other as the server has it.
    pub fn read_entity<R>(&mut self, id: EntityId, f: impl FnOnce(&dyn Entity) -> R) -> HResult<R> {
        if self.client.play.player == Some(id) {
            return self
                .client
                .play
                .player_ref()
                .map(|p| f(p))
                .ok_or_else(|| HarnessException::new("There is no player"));
        }
        self.with_server_entity(id, |e, _| f(e))
    }

    /// Changes an entity on both sides: the server's, and the client's copy of it, so a picture shows it at once.
    pub fn with_both(&mut self, id: EntityId, mut f: impl FnMut(&mut dyn Entity)) -> HResult<()> {
        self.with_server_entity(id, |e, _| f(e))?;
        self.client.play.with_entity(id, |e, _| f(e));
        Ok(())
    }

    /// `describe(e)` for an entity of the world.
    pub fn describe_entity(&mut self, id: EntityId) -> HResult<String> {
        let local = self.client.play.player == Some(id);
        self.read_entity(id, |e| crate::entity_commands::describe(e, local))
    }

    /// Every entity of the server's level the player is in, then its level entities (lightning): id, kind, place.
    pub fn all_entities(&mut self) -> HResult<Vec<(EntityId, EntityKind, [f64; 3])>> {
        let player = self.player_id()?;
        let mut all = self.with_server_level(|l| {
            let mut all = Vec::new();
            for &id in &l.entities.order {
                if let Some(e) = l.entities.get(id) {
                    let b = e.base();
                    all.push((id, e.kind(), [b.x, b.y, b.z]));
                }
            }
            for e in &l.level_entities {
                let b = e.base();
                if !all.iter().any(|(i, _, _)| *i == b.id) {
                    all.push((b.id, e.kind(), [b.x, b.y, b.z]));
                }
            }
            all
        })?;
        // The player's place is the client's.
        if let Some(p) = self.client.play.player_ref() {
            for entry in all.iter_mut().filter(|e| e.0 == player) {
                entry.2 = [p.x, p.y, p.z];
            }
        }
        Ok(all)
    }

    /// Finds an entity from a reference: its id, @player, @camera or @target (the entity under the crosshair).
    /// Variables are already substituted, so $last works too.
    pub fn entity(&mut self, r: &str) -> HResult<EntityId> {
        self.require_level()?;
        let lower = r.to_lowercase();
        if lower == "@player" || lower == "player" {
            return self.player_id();
        }
        if lower == "@camera" {
            if !self.camera_detached {
                return Err(HarnessException::new("The camera is the player's own view; use 'camera set' first"));
            }
            return Err(HarnessException::new("The free camera is not an entity of the world here; 'camera' moves it"));
        }
        if lower == "@target" {
            return match self.client.play.hit_result {
                Some(pc_core::phys::HitResult::Entity { entity, .. }) => Ok(entity),
                _ => Err(HarnessException::new("The crosshair is not on an entity")),
            };
        }
        let digits = lower.strip_prefix('#').unwrap_or(&lower);
        let Some(id) = crate::args::parse_java_int(digits) else {
            return Err(HarnessException(format!(
                "Bad entity reference '{r}': use an id, $variable, @player, @camera or @target"
            )));
        };
        let id = EntityId(id);
        if self.all_entities()?.iter().any(|(e, _, _)| *e == id) {
            return Ok(id);
        }
        Err(HarnessException(format!("No entity #{} in this world", id.0)))
    }

    /// Removes an entity from the server's level (`remove()`); the client hears of it.
    pub fn remove_entity(&mut self, id: EntityId) -> HResult<()> {
        self.with_server_entity(id, |e, level| e.remove(level))
    }

    /// Holds an entity where it is now.
    pub fn pin_entity(&mut self, id: EntityId) {
        if let Ok(pose) = self.read_entity(id, Pose::of) {
            self.pin(id, pose);
        }
    }

    /// Keeps a pinned entity where it now is.
    pub fn repin_entity(&mut self, id: EntityId) {
        if self.is_pinned(id)
            && let Ok(pose) = self.read_entity(id, Pose::of)
        {
            self.repin(id, pose);
        }
    }

    /// The dimension the player is in.
    pub fn player_dimension(&self) -> HResult<i32> {
        self.player_id()?;
        Ok(self.server.get().and_then(|s| s.connections.iter().find(|c| !c.gone).map(|c| c.dimension)).unwrap_or(0))
    }

    /// Travels to the Nether or back (`toggleDimension`): the server moves the player, then the client is let in
    /// to the other level and given the chunk it stands in, as the single-player game's travel was at once.
    pub fn toggle_dimension(&mut self) -> HResult<()> {
        self.player_id()?;
        {
            let mut s =
                self.server.get().ok_or_else(|| HarnessException::new("No world is loaded; use 'world new'"))?;
            let Some(i) = s.connections.iter().position(|c| !c.gone) else {
                return Err(HarnessException::new("There is no player"));
            };
            s.toggle_dimension(i);
        }
        self.join()
    }

    /// The difficulty on the server's levels, as the options' was on b1.7.3's level.
    pub fn set_difficulty(&mut self, d: i32) {
        if let Some(mut s) = self.server.get() {
            s.options.difficulty = d;
            for level in &mut s.levels {
                level.level.difficulty = d;
            }
        }
    }

    /// The server's inventory and health of the player, copied to the client's player at once, as the server's
    /// menu and health packets would bring them (a frozen server sends neither).
    pub fn sync_player_inventory(&mut self) -> HResult<()> {
        let (items, armor, selected, health) = self.with_server_player(|sp, _| {
            let inv = &sp.player.inventory;
            (inv.items.clone(), inv.armor.clone(), inv.selected, sp.health)
        })?;
        self.client.play.with_player(|p, _| {
            use pc_world::entity::player::Player;
            let inv = &mut p.player_mut().inventory;
            inv.items = items;
            inv.armor = armor;
            inv.selected = selected;
            p.health = health;
        });
        Ok(())
    }

    /// Respawns a dead player: its client asks, the server sends it back, and the client is placed again.
    pub fn respawn_player(&mut self) -> HResult<()> {
        self.client.play.with_player(|p, cl| pc_world::entity::player::Player::respawn(p, &mut cl.level));
        self.await_respawn()
    }

    /// Whether the player is dead.
    pub fn player_dead(&self) -> bool {
        self.client.play.player_ref().is_some_and(|p| p.health <= 0)
    }

    /// Lets packets through until a respawn the client asked for is done: b1.7.3's single-player game respawned at
    /// once, the server's takes a few round trips.
    pub fn await_respawn(&mut self) -> HResult<()> {
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            self.exchange();
            let alive = self.client.play.player_ref().is_some_and(|p| p.health > 0);
            let placed = self.client.play.connection.as_ref().is_some_and(|c| c.is_started());
            if alive && placed && self.player_chunk_loaded() {
                return Ok(());
            }
            if self.client.play.level.is_none() {
                // Left the world instead (the death screen's other button).
                return Ok(());
            }
            if Instant::now() > deadline {
                return Err(HarnessException::new("The player did not come back to life"));
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// A block broken by the player, as its own client shows it (the server tells only the others): the break's
    /// sound and chips (level event 2001), made at once.
    pub fn client_break_effect(&mut self, x: i32, y: i32, z: i32, tile: i32, data: i32) {
        let player = self.client.play.player;
        if let Some(cl) = &mut self.client.play.level {
            cl.level.level_event(player, 2001, x, y, z, tile + data * 256);
        }
        self.client.make_particles_now();
    }

    /// The player swings its arm: the client's, which tells the server and so the others.
    pub fn swing_player(&mut self) -> HResult<()> {
        self.player_id()?;
        self.client.play.with_player(|p, _| p.swing());
        Ok(())
    }

    // ---------------------------------------------------------------- pictures

    /// The frame just drawn, without making it the last image (`@last`).
    pub fn peek_frame(&mut self) -> HResult<pc_assets::RgbaImage> {
        match self.client.read_frame() {
            Some(image) => Ok(crate::images::opaque(image)),
            None => Err(HarnessException::new(
                "This window's frames cannot be read back; take pictures with the offscreen target (--window hidden)",
            )),
        }
    }

    /// The frame just drawn, which becomes the last image. Only valid at the end of a frame, when commands run.
    pub fn read_frame(&mut self) -> HResult<pc_assets::RgbaImage> {
        let image = self.peek_frame()?;
        self.last_image = Some(image.clone());
        Ok(image)
    }

    /// A file for output, under the output folder; refuses names that would leave it.
    pub fn output_file(&self, name: &str, extension: &str) -> HResult<PathBuf> {
        let mut clean = name.replace('\\', "/");
        let allowed = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '/' | '-');
        if clean.is_empty()
            || clean.starts_with('/')
            || clean.contains("..")
            || clean.contains(':')
            || !clean.chars().all(allowed)
        {
            return Err(HarnessException(format!(
                "Output names may use letters, digits, '_', '-', '.' and '/' only, and stay inside the output folder: {name}"
            )));
        }
        if !clean.to_lowercase().ends_with(extension) {
            clean.push_str(extension);
        }
        Ok(self.config.out_dir.join(clean))
    }

    /// A file to read: absolute, or relative to the output folder.
    pub fn input_file(&self, name: &str) -> PathBuf {
        let f = PathBuf::from(name);
        if f.is_absolute() {
            return f;
        }
        let f = self.config.out_dir.join(name);
        if !f.exists() && !name.to_lowercase().ends_with(".png") {
            return self.config.out_dir.join(format!("{name}.png"));
        }
        f
    }

    // ---------------------------------------------------------------- mining

    /// Digs a block as if the attack button were held on it: until it breaks, or for a number of ticks after which
    /// the dig is held (the crack stays) until mining is resumed or stopped. Resuming on the same block keeps its
    /// progress.
    pub fn start_mining(&mut self, x: i32, y: i32, z: i32, face: i32, for_ticks: i32) {
        let same = self.mining.borrow().target.is_some_and(|m| m[..3] == [x, y, z]);
        {
            let mut m = self.mining.borrow_mut();
            m.target = Some([x, y, z, face]);
            m.left = for_ticks;
        }
        if !same {
            self.mining.borrow_mut().ticks = 0;
            self.client.play.with_player(|p, _| p.swing());
            self.client.play.with_game_mode(|gm, ctx| gm.start_destroy_block(ctx, x, y, z, face));
        }
        let state = self.mining.clone();
        self.client.play.dig_hook = Some(Box::new(move |play, frame| tick_mining(&state, play, frame)));
    }

    pub fn is_mining(&self) -> bool {
        self.mining.borrow().target.is_some()
    }

    /// The block being dug, and the face it is dug from.
    pub fn mining_target(&self) -> Option<[i32; 4]> {
        self.mining.borrow().target
    }

    /// Whether a timed dig has used up its ticks and is holding its progress.
    pub fn is_mining_held(&self) -> bool {
        let m = self.mining.borrow();
        m.target.is_some() && m.left == 0
    }

    pub fn stop_mining(&mut self) {
        if self.mining.borrow_mut().target.take().is_some()
            && let Some(gm) = &mut self.client.play.game_mode
        {
            gm.stop_destroy_block();
        }
    }

    pub fn origin(&self) -> [i32; 3] {
        self.origin
    }

    pub fn set_origin(&mut self, x: i32, y: i32, z: i32) {
        self.origin = [x, y, z];
    }

    /// Sets the origin to the block the player's feet are in.
    pub fn set_origin_to_player(&mut self) {
        if let Some(p) = self.client.play.player_ref() {
            let feet = feet_block(p);
            self.set_origin(feet[0], feet[1], feet[2]);
        }
    }

    pub fn get_variable(&self, name: &str) -> Option<String> {
        match name {
            "px" | "py" | "pz" => {
                let p = self.client.play.player_ref()?;
                let axis = "xyz".find(&name[1..]).expect("one of x, y, z");
                Some(feet_block(p)[axis].to_string())
            }
            "ox" => Some(self.origin[0].to_string()),
            "oy" => Some(self.origin[1].to_string()),
            "oz" => Some(self.origin[2].to_string()),
            _ => self.variables.get(name).cloned(),
        }
    }

    pub fn set_variable(&mut self, name: &str, value: &str) {
        self.variables.insert(name.to_string(), value.to_string());
    }

    pub fn variables(&self) -> &HashMap<String, String> {
        &self.variables
    }

    // ---------------------------------------------------------------- pins

    /// Holds an entity where it is now: position, facing and no motion, applied again after every tick.
    pub fn pin(&mut self, id: EntityId, pose: Pose) {
        match self.pinned.iter_mut().find(|(e, _)| *e == id) {
            Some(entry) => entry.1 = pose,
            None => self.pinned.push((id, pose)),
        }
    }

    pub fn unpin(&mut self, id: EntityId) -> bool {
        let before = self.pinned.len();
        self.pinned.retain(|(e, _)| *e != id);
        self.pinned.len() != before
    }

    pub fn is_pinned(&self, id: EntityId) -> bool {
        self.pinned.iter().any(|(e, _)| *e == id)
    }

    /// After moving a pinned entity on purpose, keeps it at the new place.
    pub fn repin(&mut self, id: EntityId, pose: Pose) {
        if let Some(entry) = self.pinned.iter_mut().find(|(e, _)| *e == id) {
            entry.1 = pose;
        }
    }

    pub fn unpin_all(&mut self) {
        self.pinned.clear();
    }

    /// The pins, on the server's entities and on the client's copies of them.
    fn apply_pins(&mut self) {
        let pins = std::mem::take(&mut self.pinned);
        let mut kept = Vec::with_capacity(pins.len());
        for (id, pose) in pins {
            let alive = self
                .with_server_level(|l| {
                    l.with_entity(id, |e, _| {
                        if e.base().removed {
                            return false;
                        }
                        hold(e, &pose);
                        true
                    })
                })
                .ok()
                .flatten()
                .unwrap_or(false);
            if !alive {
                continue;
            }
            self.client.play.with_entity(id, |e, _| hold(e, &pose));
            kept.push((id, pose));
        }
        // Pins made while applying these (none today) stay after them.
        kept.append(&mut self.pinned);
        self.pinned = kept;
    }

    // ---------------------------------------------------------------- camera

    pub fn is_camera_detached(&self) -> bool {
        self.camera_detached
    }

    /// Back to looking through the player's eyes. The free camera is let go.
    pub fn camera_to_player(&mut self) {
        self.camera_detached = false;
        self.client.play.camera_entity = None;
    }

    /// Detaches the view from the player: the eye goes to (x, y, z) looking along yaw and pitch.
    pub fn place_camera(&mut self, x: f64, eye_y: f64, z: f64, yaw: f32, pitch: f32) -> HResult<()> {
        self.require_level()?;
        let play = &mut self.client.play;
        let has = play.camera_entity.as_mut().and_then(|e| e.downcast_mut::<HarnessCamera>()).is_some();
        if !has {
            if play.level.is_none() {
                return Err(HarnessException::new("No world is loaded; use 'world new'"));
            }
            play.camera_entity = Some(Box::new(HarnessCamera::new()));
        }
        if let Some(camera) = play.camera_entity.as_mut().and_then(|e| e.downcast_mut::<HarnessCamera>()) {
            camera.place(x, eye_y, z, yaw, pitch);
        }
        self.camera_detached = true;
        Ok(())
    }

    /// Where the view is: the free camera's eye, or the player's (its `y` is its eyes), with its yaw and pitch.
    pub fn view_pose(&self) -> HResult<[f64; 5]> {
        self.require_level()?;
        let play = &self.client.play;
        let e: &dyn Entity = match &play.camera_entity {
            Some(c) => &**c,
            None => play.player_ref().ok_or_else(|| HarnessException::new("There is no player"))?,
        };
        let b = e.base();
        Ok([b.x, b.y, b.z, b.y_rot as f64, b.x_rot as f64])
    }

    /// Changes the render size; in a window, asks the window for it.
    pub fn set_resolution(&mut self, width: i32, height: i32) -> HResult<()> {
        if !(16..=8192).contains(&width) || !(16..=8192).contains(&height) {
            return Err(HarnessException::new("Resolution must be between 16 and 8192 on each side"));
        }
        self.client.set_size(width as u32, height as u32);
        Ok(())
    }
}

impl ArgsContext for TestHarness {
    fn variable(&self, name: &str) -> Option<String> {
        self.get_variable(name)
    }

    fn origin(&self) -> [i32; 3] {
        self.origin
    }
}

/// The block an entity's feet are in.
pub fn feet_block(e: &dyn Entity) -> [i32; 3] {
    let b = e.base();
    [b.x.floor() as i32, (b.bb.y0 + 0.001).floor() as i32, b.z.floor() as i32]
}

/// Puts an entity at a feet position and facing, with no interpolation from where it was.
pub fn teleport(e: &mut dyn Entity, x: f64, feet_y: f64, z: f64, yaw: f32, pitch: f32) {
    let b = e.base_mut();
    b.move_to(x, feet_y, z, yaw, pitch);
    b.y_rot_o = yaw;
    b.x_rot_o = pitch;
    b.xd = 0.0;
    b.yd = 0.0;
    b.zd = 0.0;
    b.reset_fall_distance();
    if let Some(m) = e.as_mob_mut() {
        let m = m.mob_mut();
        m.y_body_rot = yaw;
        m.y_body_rot_o = yaw;
    }
}

/// Holds an entity at a pose: position, facing, no motion and no fall.
fn hold(e: &mut dyn Entity, p: &Pose) {
    let b = e.base_mut();
    b.x = p.x;
    b.xo = p.x;
    b.x_old = p.x;
    b.y = p.y;
    b.yo = p.y;
    b.y_old = p.y;
    b.z = p.z;
    b.zo = p.z;
    b.z_old = p.z;
    b.set_pos(p.x, p.y, p.z);
    b.y_rot = p.y_rot;
    b.y_rot_o = p.y_rot;
    b.x_rot = p.x_rot;
    b.x_rot_o = p.x_rot;
    b.xd = 0.0;
    b.yd = 0.0;
    b.zd = 0.0;
    b.reset_fall_distance();
    if let Some(m) = e.as_mob_mut() {
        let m = m.mob_mut();
        m.y_body_rot = p.body_rot;
        m.y_body_rot_o = p.body_rot;
        m.walk_anim_speed = 0.0;
        m.walk_anim_speed_o = 0.0;
    }
}

/// Runs a command's code, turning a panic into an error as Java's harness turned an exception into one.
pub fn run_guarded<T>(f: impl FnOnce() -> HResult<T>) -> HResult<T> {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(r) => r,
        Err(panic) => {
            let message = panic
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| panic.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_else(|| "a panic".into());
            println!("[harness] command threw: {message}");
            Err(HarnessException(format!("panicked: {message}")))
        }
    }
}

/// Where an entity is and how it faces, now and last tick, with a mob's body and the swing of its legs.
struct EntityPlace {
    now: [f64; 3],
    before: [f64; 3],
    old: [f64; 3],
    rot: [f32; 4],
    mob: Option<[f32; 5]>,
}

impl EntityPlace {
    fn of(e: &dyn Entity) -> Self {
        let b = e.base();
        EntityPlace {
            now: [b.x, b.y, b.z],
            before: [b.xo, b.yo, b.zo],
            old: [b.x_old, b.y_old, b.z_old],
            rot: [b.y_rot, b.x_rot, b.y_rot_o, b.x_rot_o],
            mob: e.as_mob().map(|m| {
                let m = m.mob();
                [m.y_body_rot, m.y_body_rot_o, m.walk_anim_speed_o, m.walk_anim_speed, m.walk_anim_pos]
            }),
        }
    }

    fn put(&self, e: &mut dyn Entity) {
        let [x, y, z] = self.now;
        let b = e.base_mut();
        b.set_pos(x, y, z);
        [b.xo, b.yo, b.zo] = self.before;
        [b.x_old, b.y_old, b.z_old] = self.old;
        [b.y_rot, b.x_rot, b.y_rot_o, b.x_rot_o] = self.rot;
        if let (Some(m), Some(e)) = (self.mob, e.as_mob_mut()) {
            let mob = e.mob_mut();
            [mob.y_body_rot, mob.y_body_rot_o, mob.walk_anim_speed_o, mob.walk_anim_speed, mob.walk_anim_pos] = m;
            mob.l_steps = 0;
        }
    }
}
