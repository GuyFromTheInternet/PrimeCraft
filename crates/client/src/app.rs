//! The drivers that run a [`Client`]: in a window under winit's event loop, or offscreen in a plain loop.

use crate::config::ClientConfig;
use crate::game::{Client, ClientError};
use pc_protocol::{LocalServer, ServerLauncher, ServerStatus};
use std::path::Path;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::WindowId;

/// Runs the game in a window until it quits.
pub fn run_windowed(config: ClientConfig, launcher: ServerLauncher) -> Result<(), ClientError> {
    let launcher = remote_or(&config, launcher);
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

/// Runs the game without a window for `seconds` of real time (and until it has joined its server), then writes the
/// last frame to `screenshot` as a PNG. The start of the harness's offscreen mode.
pub fn run_offscreen(
    config: ClientConfig,
    launcher: ServerLauncher,
    seconds: f32,
    screenshot: &Path,
) -> Result<(), ClientError> {
    let launcher = remote_or(&config, launcher);
    let mut client = Client::start_offscreen(&config, launcher)?;
    let start = Instant::now();
    while client.is_running() && (start.elapsed().as_secs_f32() < seconds || !client.is_joined()) {
        if start.elapsed() > Duration::from_secs_f32(seconds + 30.0) {
            return Err(ClientError::Other("the server never let the client in".into()));
        }
        client.frame();
        std::thread::sleep(Duration::from_millis(5));
    }
    let image = client.read_frame().expect("an offscreen client has a frame to read");
    std::fs::write(screenshot, pc_assets::encode_png(&image))?;
    tracing::info!("wrote {}x{} frame to {}", image.width, image.height, screenshot.display());
    client.shutdown();
    Ok(())
}

/// The launcher to use: one that joins `config.connect` over TCP if it is set, else `local`.
fn remote_or(config: &ClientConfig, local: ServerLauncher) -> ServerLauncher {
    let Some(address) = config.connect.clone() else { return local };
    Box::new(move |_| {
        let address = with_default_port(&address);
        tracing::info!("connecting to {address}");
        let link =
            pc_protocol::tcp::connect(address.as_str()).map_err(|e| format!("could not connect to {address}: {e}"))?;
        Ok((Box::new(RemoteServer) as Box<dyn LocalServer>, link))
    })
}

/// `host` becomes `host:25565`, as b1.7.3's connect screen did; `host:port` and `[v6]:port` stay.
fn with_default_port(address: &str) -> String {
    let has_port = match address.rfind(']') {
        Some(end) => address[end..].contains(':'),
        None => address.matches(':').count() == 1,
    };
    if has_port { address.to_owned() } else { format!("{address}:{}", pc_protocol::DEFAULT_PORT) }
}

/// A server in another process: nothing here to stop or measure.
struct RemoteServer;

impl LocalServer for RemoteServer {
    fn status(&self) -> ServerStatus {
        ServerStatus::default()
    }

    fn stop(self: Box<Self>) {}
}

#[cfg(test)]
mod tests {
    use super::with_default_port;

    #[test]
    fn default_port() {
        assert_eq!(with_default_port("localhost"), "localhost:25565");
        assert_eq!(with_default_port("example.org:25612"), "example.org:25612");
        assert_eq!(with_default_port("[::1]"), "[::1]:25565");
        assert_eq!(with_default_port("[::1]:7"), "[::1]:7");
    }
}
