//! `Client`: what `net.minecraft.client.Minecraft` was, minus the window's event loop, which is the driver's
//! ([`crate::app`]). Each frame runs the body of b1.7.3's `Minecraft.run()` loop: advance the timer, run the ticks that
//! are due, draw at the partial tick.
//!
//! Shell state: it joins its integrated server, follows the server's clock, and draws the placeholder sky. The rest of
//! `Minecraft` (screens, the level, the player, the renderers) arrives with the work packages.

use crate::config::ClientConfig;
use crate::shell_sky;
use crate::timer::Timer;
use pc_assets::{AssetError, Assets, RgbaImage};
use pc_audio::{SoundEngine, SoundOptions};
use pc_core::EntityId;
use pc_platform::Window;
use pc_platform::keys;
use pc_protocol::{
    ClientLink, ClientboundPacket, LinkError, LocalServer, PROTOCOL_VERSION, ServerLauncher, ServerboundPacket,
};
use pc_render::shell::{ShellScene, ShellSky};
use pc_render::{Gpu, GpuError, OffscreenTarget, WindowSurface};
use std::time::Instant;
use winit::event::{DeviceEvent, WindowEvent};
use winit::event_loop::ActiveEventLoop;

#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    #[error(transparent)]
    Window(#[from] pc_platform::WindowError),
    #[error(transparent)]
    Gpu(#[from] GpuError),
    #[error(transparent)]
    Asset(#[from] AssetError),
    #[error("the integrated server did not start: {0}")]
    Server(String),
    #[error("the event loop failed: {0}")]
    EventLoop(#[from] winit::error::EventLoopError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Other(String),
}

/// Where frames go.
#[allow(clippy::large_enum_variant, reason = "one per client, made once")]
enum Output {
    Window { window: Window, surface: WindowSurface },
    Offscreen { target: OffscreenTarget },
}

pub struct Client {
    pub timer: Timer,
    output: Output,
    gpu: Gpu,
    #[allow(dead_code)]
    assets: Assets,
    scene: ShellScene,
    server: Option<Box<dyn LocalServer>>,
    connection: Option<ClientLink>,
    player: Option<EntityId>,
    /// The level's clock as this client knows it: set by the server every second, counted on in between.
    level_time: i64,
    running: bool,
    vsync: bool,
    frames: u32,
    fps: u32,
    second_started: Instant,
    title: String,
    /// The game's sound: the player's own files, or silence (WP20).
    sound: SoundEngine,
}

impl Client {
    /// Opens the game window, starts the integrated server and joins it.
    pub fn start_windowed(
        event_loop: &ActiveEventLoop,
        config: &ClientConfig,
        launcher: ServerLauncher,
    ) -> Result<Self, ClientError> {
        let title = format!("PrimeCraft {}", env!("CARGO_PKG_VERSION"));
        let window = Window::create(event_loop, &title, config.width, config.height, true)?;
        let (gpu, surface) = Gpu::for_window(window.handle())?;
        let format = surface.format();
        Self::start(Output::Window { window, surface }, gpu, format, config, launcher, title)
    }

    /// Starts without a window, drawing into an offscreen frame of the configured size.
    pub fn start_offscreen(config: &ClientConfig, launcher: ServerLauncher) -> Result<Self, ClientError> {
        let gpu = Gpu::headless()?;
        let target = OffscreenTarget::new(&gpu, config.width, config.height);
        let title = String::new();
        Self::start(Output::Offscreen { target }, gpu, OffscreenTarget::FORMAT, config, launcher, title)
    }

    fn start(
        output: Output,
        gpu: Gpu,
        format: wgpu::TextureFormat,
        config: &ClientConfig,
        mut launcher: ServerLauncher,
        title: String,
    ) -> Result<Self, ClientError> {
        let assets = Assets::locate()?;
        let scene = ShellScene::new(&gpu, &assets, format)?;
        let mut sound = SoundEngine::new();
        if let Some(dir) = pc_audio::sound_folder::locate(Some(assets.root())) {
            sound.load_folder(&dir);
        }
        // Offscreen runs take pictures for tests and the harness, which plays with sound off as the Java harness did.
        let offscreen = matches!(output, Output::Offscreen { .. });
        sound.init(if offscreen { SoundOptions::OFF } else { SoundOptions::default() });
        let (server, connection) = launcher(&config.world).map_err(ClientError::Server)?;
        connection
            .send(ServerboundPacket::Hello { protocol: PROTOCOL_VERSION, username: config.world.username.clone() })
            .map_err(|e| ClientError::Server(e.to_string()))?;
        Ok(Self {
            timer: Timer::new(20.0),
            output,
            gpu,
            assets,
            scene,
            server: Some(server),
            connection: Some(connection),
            player: None,
            level_time: config.world.start_time,
            running: true,
            vsync: config.vsync,
            frames: 0,
            fps: 0,
            second_started: Instant::now(),
            title,
            sound,
        })
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    /// Whether the server has let the player in.
    pub fn is_joined(&self) -> bool {
        self.player.is_some()
    }

    pub fn stop(&mut self) {
        self.running = false;
    }

    /// One pass of b1.7.3's `Minecraft.run()` loop.
    pub fn frame(&mut self) {
        if let Output::Window { window, .. } = &self.output {
            if window.should_close() {
                self.stop();
                return;
            }
        }
        self.timer.advance_time();
        for _ in 0..self.timer.ticks {
            self.tick();
        }
        self.render(self.timer.a);
        self.count_frame();
    }

    /// One client tick: input, then what the server sent, then the client's own clock.
    pub fn tick(&mut self) {
        self.handle_input();
        self.handle_packets();
        if self.player.is_some() {
            // b1.7.3's MultiPlayerLevel counts its clock on between the server's time packets.
            self.level_time += 1;
            // b1.7.3's game mode ticks the music while a level is open.
            self.sound.play_music_tick();
        }
    }

    /// Placeholder controls until screens and play are ported: click to grab the mouse, Escape to free it (or quit
    /// when it is free), F11 for fullscreen.
    fn handle_input(&mut self) {
        let Output::Window { window, .. } = &mut self.output else { return };
        while let Some(event) = window.keyboard.next_event() {
            if event.state != pc_platform::KeyState::Press {
                continue;
            }
            match event.key {
                keys::KEY_ESCAPE if window.mouse.is_grabbed() => window.set_mouse_grabbed(false),
                keys::KEY_ESCAPE => self.running = false,
                keys::KEY_F11 => {
                    let fullscreen = !window.is_fullscreen();
                    window.set_fullscreen(fullscreen);
                }
                _ => {}
            }
        }
        while window.mouse.next() {
            if window.mouse.event_button() == 0 && window.mouse.event_button_state() && !window.mouse.is_grabbed() {
                window.set_mouse_grabbed(true);
            }
        }
        // Turning the camera comes with the player port; take the movement so it does not pile up.
        let _ = (window.mouse.get_dx(), window.mouse.get_dy());
    }

    fn handle_packets(&mut self) {
        let Some(connection) = &self.connection else { return };
        loop {
            let packet = match connection.try_recv() {
                Ok(Some(packet)) => packet,
                Ok(None) => break,
                Err(LinkError::Closed) => {
                    tracing::warn!("lost the connection to the server");
                    self.connection = None;
                    self.running = false;
                    break;
                }
            };
            match packet {
                ClientboundPacket::Welcome { entity, level_time, spawn } => {
                    tracing::info!("joined as entity {} at {:?}", entity.0, spawn);
                    self.player = Some(entity);
                    self.level_time = level_time;
                }
                ClientboundPacket::KeepAlive { id } => {
                    let _ = connection.send(ServerboundPacket::KeepAlive { id });
                }
                ClientboundPacket::SetTime { time } => self.level_time = time,
                ClientboundPacket::Disconnect { reason } => {
                    tracing::warn!("disconnected: {reason}");
                    self.connection = None;
                    self.running = false;
                    break;
                }
            }
        }
    }

    /// Draws a frame at partial tick `a`.
    pub fn render(&mut self, a: f32) {
        let td = shell_sky::time_of_day(self.level_time, a);
        let sky = ShellSky { zenith: shell_sky::sky_colour(td), horizon: shell_sky::fog_colour(td), time_of_day: td };
        let mut encoder =
            self.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame") });
        match &mut self.output {
            Output::Window { window, surface } => {
                if window.is_iconified() {
                    // Nothing to draw into; don't spin the CPU while minimised.
                    std::thread::sleep(std::time::Duration::from_millis(10));
                    return;
                }
                surface.resize(window.framebuffer_width(), window.framebuffer_height());
                surface.set_vsync(self.vsync);
                let Some(frame) = surface.acquire(&self.gpu) else { return };
                let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
                let (width, height) = surface.size();
                self.scene.draw(&self.gpu, &mut encoder, &view, width, height, &sky);
                self.gpu.queue.submit([encoder.finish()]);
                window.handle().pre_present_notify();
                self.gpu.queue.present(frame);
            }
            Output::Offscreen { target } => {
                self.scene.draw(&self.gpu, &mut encoder, &target.view, target.width, target.height, &sky);
                self.gpu.queue.submit([encoder.finish()]);
            }
        }
    }

    /// The last frame drawn offscreen; `None` when drawing to a window.
    pub fn read_frame(&self) -> Option<RgbaImage> {
        match &self.output {
            Output::Offscreen { target } => Some(target.read(&self.gpu)),
            Output::Window { .. } => None,
        }
    }

    fn count_frame(&mut self) {
        self.frames += 1;
        if self.second_started.elapsed().as_secs_f32() >= 1.0 {
            self.fps = self.frames;
            self.frames = 0;
            self.second_started = Instant::now();
            if let Output::Window { window, .. } = &self.output {
                let status = self.server.as_ref().map(|s| s.status()).unwrap_or_default();
                window.set_title(&format!(
                    "{} | {} fps | server {:.1} tps, {:.2} ms/tick | time {}",
                    self.title, self.fps, status.tps, status.mspt, self.level_time
                ));
            }
        }
    }

    pub fn window_event(&mut self, event: &WindowEvent) {
        if let Output::Window { window, .. } = &mut self.output {
            window.handle_window_event(event);
        }
    }

    pub fn device_event(&mut self, event: &DeviceEvent) {
        if let Output::Window { window, .. } = &mut self.output {
            window.handle_device_event(event);
        }
    }

    pub fn request_redraw(&self) {
        if let Output::Window { window, .. } = &self.output {
            window.request_redraw();
        }
    }

    /// Leaves the server and stops it. Safe to call more than once.
    pub fn shutdown(&mut self) {
        if let Some(connection) = self.connection.take() {
            let _ = connection.send(ServerboundPacket::Disconnect { reason: "Quitting".into() });
        }
        if let Some(server) = self.server.take() {
            server.stop();
        }
        self.sound.destroy();
        self.running = false;
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        self.shutdown();
    }
}
