//! Starts the game under the harness (Java: `HarnessMain`): no window by default (it draws offscreen), a fresh flat
//! world, and commands taken from scripts and from a local socket. See [`USAGE`] and the `help` command.

use crate::harness_config::{ConfigError, HarnessConfig, USAGE};
use crate::harness_server::HarnessServer;
use crate::stepped_server::SteppedServer;
use crate::test_harness::{HarnessHandle, TestHarness};
use pc_client::{Client, ClientConfig, ClientError};
use pc_protocol::WorldSettings;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Duration;
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::WindowId;

/// The game under the harness, or (`client ...`) the client that talks to one. Returns the exit code: 0 all passed,
/// 1 something failed, 2 the game crashed, 3 timed out, 64 bad options.
pub fn main(args: &[String]) -> i32 {
    if args.first().is_some_and(|a| a == "client") {
        return crate::harness_client::main(&args[1..]);
    }
    let mut config = match HarnessConfig::parse(args) {
        Ok(c) => c,
        Err(ConfigError(message)) => {
            if !message.is_empty() {
                eprintln!("{message}");
                eprintln!();
            }
            eprintln!("{USAGE}");
            return if message.is_empty() { 0 } else { 64 };
        }
    };
    config.game_dir = crate::meta_commands::absolute(&config.game_dir);
    config.out_dir = crate::meta_commands::absolute(&config.out_dir);
    if std::fs::create_dir_all(&config.game_dir).is_err() {
        eprintln!("Cannot create {}", config.game_dir.display());
        return 1;
    }
    // Every run starts from the default options, so that one run's 'option' changes cannot alter the next run's
    // pictures.
    let options = config.game_dir.join("options.txt");
    if !config.keep_options && options.exists() && std::fs::remove_file(&options).is_err() {
        eprintln!("Cannot delete {} to start from the default options", options.display());
        return 1;
    }
    pc_core::randoms::set_exact(config.exact || std::env::var_os("PRIMECRAFT_EXACT").is_some());
    pc_core::mth::init();

    if config.visible { run_windowed(config) } else { run_offscreen(config) }
}

fn client_config(config: &HarnessConfig) -> ClientConfig {
    ClientConfig {
        width: config.width as u32,
        height: config.height as u32,
        vsync: false,
        world: WorldSettings {
            name: config.world_name.clone(),
            level_name: None,
            seed: config.seed,
            username: config.user_name.clone(),
            start_time: 0,
        },
        connect: None,
        game_dir: Some(config.game_dir.clone()),
        title_screen: true,
        // The harness holds the time of day itself (`time`).
        hold_day_time: None,
        // The Java harness never started the resource download thread.
        download_resources: false,
    }
}

/// The harness's start-up after the client exists: the watchdog, the socket, the world and the scripts.
fn start(h: &mut TestHarness) -> Result<Option<HarnessServer>, i32> {
    let handle = h.handle();
    if h.config.timeout_seconds > 0 {
        let seconds = h.config.timeout_seconds as u64;
        let watchdog = handle.clone();
        let _ = std::thread::Builder::new().name("Harness watchdog".into()).spawn(move || {
            std::thread::sleep(Duration::from_secs(seconds));
            println!("[harness] TIMEOUT after {seconds}s");
            watchdog.abort("timed out");
            std::process::exit(3);
        });
    }
    let server = if h.config.port > 0 {
        match HarnessServer::start(handle.clone(), h.config.port as u16) {
            Ok(s) => Some(s),
            Err(e) => {
                println!(
                    "[harness] CRASH: Cannot listen on 127.0.0.1:{} (is another harness running?): {e}",
                    h.config.port
                );
                return Err(2);
            }
        }
    } else {
        None
    };
    if let Err(e) = h.on_startup() {
        println!("[harness] CRASH: start-up failed: {}", e.0);
        handle.abort(&format!("the game crashed: {}", e.0));
        return Err(2);
    }
    println!(
        "[harness] ready: {}{}x{}{}, screenshots in {}",
        if h.is_offscreen() { "offscreen " } else { "window " },
        h.client.play.width,
        h.client.play.height,
        if server.is_some() { format!(", listening on 127.0.0.1:{}", h.config.port) } else { String::new() },
        h.config.out_dir.display()
    );
    if !h.config.scripts.is_empty() {
        let c = &h.config;
        crate::script_runner::start(handle, c.scripts.clone(), c.out_dir.clone(), c.fail_fast, c.keep_open);
    }
    Ok(server)
}

/// One frame, a crash ending the game as Java's `onCrash` did.
fn guarded_frame(h: &mut TestHarness, handle: &HarnessHandle) -> bool {
    match catch_unwind(AssertUnwindSafe(|| h.frame())) {
        Ok(()) => true,
        Err(panic) => {
            let message = panic
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| panic.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_else(|| "a panic".into());
            println!("[harness] CRASH: {message}");
            handle.abort(&format!("the game crashed: {message}"));
            false
        }
    }
}

/// As the game shuts down: socket clients get a moment to receive their last replies, then the world is saved.
fn finish(h: &mut TestHarness, server: Option<HarnessServer>) -> i32 {
    if let Some(mut server) = server {
        server.close(Duration::from_millis(1000));
    }
    h.client.shutdown();
    h.server.stop();
    h.exit_code()
}

/// A harness drawing offscreen, before its start-up: no world yet, no socket, no scripts. For tests, which then call
/// [`TestHarness::on_startup`] and [`TestHarness::run_line`].
pub fn start_offscreen(config: HarnessConfig) -> Result<TestHarness, ClientError> {
    let stepped = SteppedServer::new(config.game_dir.join("saves"));
    let client = Client::start_offscreen(&client_config(&config), stepped.launcher())?;
    Ok(TestHarness::new(client, stepped, config, true))
}

fn run_offscreen(config: HarnessConfig) -> i32 {
    let mut h = match start_offscreen(config) {
        Ok(h) => h,
        Err(e) => {
            println!("[harness] CRASH: the game could not start: {e}");
            return 2;
        }
    };
    let server = match start(&mut h) {
        Ok(s) => s,
        Err(code) => return code,
    };
    let handle = h.handle();
    while h.client.is_running() {
        if !guarded_frame(&mut h, &handle) {
            return 2;
        }
    }
    finish(&mut h, server)
}

/// `--window visible`: the same harness, drawing into a window under winit's event loop.
fn run_windowed(config: HarnessConfig) -> i32 {
    let event_loop = match EventLoop::new() {
        Ok(l) => l,
        Err(e) => {
            println!("[harness] CRASH: no window: {e}");
            return 2;
        }
    };
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = WindowApp { config: Some(config), harness: None, server: None, exit: 0 };
    if let Err(e) = event_loop.run_app(&mut app) {
        println!("[harness] CRASH: {e}");
        return 2;
    }
    app.exit
}

struct WindowApp {
    config: Option<HarnessConfig>,
    harness: Option<TestHarness>,
    server: Option<HarnessServer>,
    exit: i32,
}

impl WindowApp {
    fn end(&mut self, event_loop: &ActiveEventLoop, crashed: bool) {
        if let Some(mut h) = self.harness.take() {
            let code = finish(&mut h, self.server.take());
            self.exit = if crashed { 2 } else { code };
        }
        event_loop.exit();
    }
}

impl ApplicationHandler for WindowApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let Some(config) = self.config.take() else { return };
        let stepped = SteppedServer::new(config.game_dir.join("saves"));
        let client = match Client::start_windowed(event_loop, &client_config(&config), stepped.launcher()) {
            Ok(c) => c,
            Err(e) => {
                println!("[harness] CRASH: the game could not start: {e}");
                self.exit = 2;
                event_loop.exit();
                return;
            }
        };
        let mut h = TestHarness::new(client, stepped, config, false);
        match start(&mut h) {
            Ok(server) => {
                self.server = server;
                self.harness = Some(h);
            }
            Err(code) => {
                self.exit = code;
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _window: WindowId, event: WindowEvent) {
        let Some(h) = self.harness.as_mut() else { return };
        let mut crashed = false;
        match event {
            WindowEvent::RedrawRequested => {
                let handle = h.handle();
                crashed = !guarded_frame(h, &handle);
            }
            other => h.client.window_event(&other),
        }
        if crashed || !h.client.is_running() {
            self.end(event_loop, crashed);
        }
    }

    fn device_event(&mut self, _event_loop: &ActiveEventLoop, _device: DeviceId, event: DeviceEvent) {
        if let Some(h) = self.harness.as_mut() {
            h.client.device_event(&event);
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(h) = &self.harness {
            h.client.request_redraw();
        }
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(mut h) = self.harness.take() {
            finish(&mut h, self.server.take());
        }
    }
}
