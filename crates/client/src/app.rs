//! The drivers that run a [`Client`]: in a window under winit's event loop, or offscreen in a plain loop.

use crate::config::ClientConfig;
use crate::game::{Client, ClientError};
use pc_protocol::ServerLauncher;
use std::path::Path;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::WindowId;

/// Runs the game in a window until it quits.
pub fn run_windowed(config: ClientConfig, launcher: ServerLauncher) -> Result<(), ClientError> {
    let event_loop = EventLoop::new()?;
    // Draw as fast as the present mode lets us; VSync paces the loop when it is on.
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App { config, launcher: Some(launcher), client: None, error: None };
    event_loop.run_app(&mut app)?;
    app.error.map_or(Ok(()), Err)
}

struct App {
    config: ClientConfig,
    launcher: Option<ServerLauncher>,
    client: Option<Client>,
    error: Option<ClientError>,
}

impl App {
    fn finish(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(mut client) = self.client.take() {
            client.shutdown();
        }
        event_loop.exit();
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.client.is_some() {
            return;
        }
        let Some(launcher) = self.launcher.take() else { return };
        match Client::start_windowed(event_loop, &self.config, launcher) {
            Ok(client) => self.client = Some(client),
            Err(e) => {
                self.error = Some(e);
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _window: WindowId, event: WindowEvent) {
        let Some(client) = self.client.as_mut() else { return };
        match event {
            WindowEvent::RedrawRequested => client.frame(),
            other => client.window_event(&other),
        }
        if !client.is_running() {
            self.finish(event_loop);
        }
    }

    fn device_event(&mut self, _event_loop: &ActiveEventLoop, _device: DeviceId, event: DeviceEvent) {
        if let Some(client) = self.client.as_mut() {
            client.device_event(&event);
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(client) = &self.client {
            client.request_redraw();
        }
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(mut client) = self.client.take() {
            client.shutdown();
        }
    }
}

/// The frames drawn of the held world before an offscreen picture is read: sections built on the workers and light
/// still on their way land meanwhile, as the harness's screenshot waited for them.
const HELD_FRAMES: usize = 10;

/// Runs the game without a window for `seconds` of real time (and, unless it started at the title screen, until it has
/// joined its server), then holds the world still ([`Client::hold_for_picture`]) and writes its picture to
/// `screenshot` as a PNG. The start of the harness's offscreen mode.
pub fn run_offscreen(
    config: ClientConfig,
    launcher: ServerLauncher,
    seconds: f32,
    screenshot: &Path,
) -> Result<(), ClientError> {
    let mut client = Client::start_offscreen(&config, launcher)?;
    let start = Instant::now();
    let wait_for_join = !config.title_screen || config.connect.is_some();
    while client.is_running() && (start.elapsed().as_secs_f32() < seconds || (wait_for_join && !client.is_joined())) {
        if start.elapsed() > Duration::from_secs_f32(seconds + 30.0) {
            return Err(ClientError::Other("the server never let the client in".into()));
        }
        client.frame();
        std::thread::sleep(Duration::from_millis(5));
    }
    // The picture is of the world held still, as the Java harness took its screenshots: the same scene gives the same
    // picture whatever the run's timing, and the Java game's picture of it (CLAUDE.md, "Comparing with the Java game").
    client.hold_for_picture(config.hold_day_time);
    for _ in 0..HELD_FRAMES {
        client.held_frame();
    }
    let image = client.read_frame().expect("an offscreen client has a frame to read");
    std::fs::write(screenshot, pc_assets::encode_png(&image))?;
    tracing::info!("wrote {}x{} frame to {}", image.width, image.height, screenshot.display());
    client.shutdown();
    Ok(())
}
