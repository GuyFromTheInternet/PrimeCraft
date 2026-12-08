//! `Client`: what `net.minecraft.client.Minecraft` was, minus the window's event loop, which is the driver's
//! ([`crate::app`]). Each frame runs the body of b1.7.3's `Minecraft.run()` loop: advance the timer, run the ticks that
//! are due, draw at the partial tick.
//!
//! It joins its integrated server, follows the server's clock, and draws the sky over the spawn point through the
//! render system ([`pc_render::game_renderer::GameRenderer`]). The rest of `Minecraft` (screens, the level, the player, the
//! level's renderer) arrives with the work packages.

use crate::config::ClientConfig;
use crate::timer::Timer;
use pc_assets::{AssetError, Assets, RgbaImage};
use pc_audio::{SoundEngine, SoundOptions};
use pc_core::EntityId;
use pc_platform::Window;
use pc_platform::keys;
use pc_protocol::{
    ClientLink, ClientboundPacket, LinkError, LocalServer, PROTOCOL_VERSION, ServerLauncher, ServerboundPacket,
};
use pc_render::game_renderer::{GameRenderer, SkyView};
use pc_render::gpu::{RenderSystem, RenderTarget, SceneTarget};
use pc_render::sky::{NeutralLight, SkyCamera, SkyLevelState, SkyOptions};
use pc_render::textures::Textures;
use pc_render::{Gpu, GpuError, OffscreenTarget, WindowSurface};
use pc_world::dimension::Dimension;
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
    Offscreen { target: OffscreenTarget, frame: RenderTarget },
}

/// What draws the frame: the render system, the scene's picture, the textures and the game's renderer. (b1.7.3: the
/// parts of `Minecraft` that `GameRenderer` and `LevelRenderer` drew with.)
struct Drawing {
    rs: RenderSystem,
    scene: SceneTarget,
    textures: Textures,
    game_renderer: GameRenderer,
    /// What the sky reads of the level. WP13: the client's level fills it (time, weather, dimension, light).
    level: SkyLevelState,
    /// Where the sky is seen from. WP13: the camera entity, once the player is ported.
    camera: SkyCamera,
    view: SkyView,
    options: SkyOptions,
}

pub struct Client {
    pub timer: Timer,
    output: Output,
    gpu: Gpu,
    drawing: Drawing,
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
        Self::start(Output::Window { window, surface }, gpu, config, launcher, title)
    }

    /// Starts without a window, drawing into an offscreen frame of the configured size.
    pub fn start_offscreen(config: &ClientConfig, launcher: ServerLauncher) -> Result<Self, ClientError> {
        let gpu = Gpu::headless()?;
        let target = OffscreenTarget::new(&gpu, config.width, config.height);
        let frame =
            RenderTarget::new((target.view.clone(), OffscreenTarget::FORMAT), None, None, target.width, target.height);
        let title = String::new();
        Self::start(Output::Offscreen { target, frame }, gpu, config, launcher, title)
    }

    fn start(
        output: Output,
        gpu: Gpu,
        config: &ClientConfig,
        mut launcher: ServerLauncher,
        title: String,
    ) -> Result<Self, ClientError> {
        let assets = Assets::locate()?;
        let mut rs = RenderSystem::new(&gpu, &assets)?;
        let scene = SceneTarget::new(&gpu, &assets)?;
        let textures = Textures::new(&rs, assets.clone());
        let mut game_renderer = GameRenderer::new(&mut rs, &assets)?;
        // WP16: the world's light lights the frame, in NeutralLight's place. WP13: its view (the Brightness option, the
        // camera under water or lava) from the options and the player.
        game_renderer.world_light = Some(pc_render::light::WorldLight::new());
        let dimension =
            Dimension::get_new(0, config.world.seed).ok_or_else(|| ClientError::Other("no overworld".into()))?;
        let mut level = SkyLevelState::new(dimension, config.world.seed);
        level.time = config.world.start_time;
        let drawing = Drawing {
            rs,
            scene,
            textures,
            game_renderer,
            level,
            camera: SkyCamera::at(0.5, 65.62, 0.5, 1.62),
            view: SkyView::default(),
            options: SkyOptions::default(),
        };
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
            drawing,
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
            self.tick_sky();
            // WP13: the local player, for the hand.
            self.drawing.game_renderer.tick(None, true);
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

    /// The sky's tick (`GameRenderer.tick`'s `atmosphere.tick()`), and the thunder it makes played where it is heard
    /// (`LevelRenderer.playSound`).
    fn tick_sky(&mut self) {
        let d = &mut self.drawing;
        d.level.time = self.level_time;
        d.game_renderer.atmosphere.tick(&d.level, &d.camera, &d.options);
        for s in d.game_renderer.atmosphere.take_sounds() {
            let (dx, dy, dz) = (s.x - d.camera.x, s.y - d.camera.y, s.z - d.camera.z);
            if pc_audio::in_hearing_range(dx * dx + dy * dy + dz * dz, s.volume) {
                self.sound.play(s.name, s.x as f32, s.y as f32, s.z as f32, s.volume, s.pitch);
            }
        }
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
                ClientboundPacket::Welcome { entity, level_time, spawn, .. } => {
                    tracing::info!("joined as entity {} at {:?}", entity.0, spawn);
                    self.player = Some(entity);
                    self.level_time = level_time;
                    // The sky is seen from the spawn point, at a player's eyes, until the player is ported (WP13).
                    let (x, y, z) = (spawn.x as f64 + 0.5, spawn.y as f64 + 1.62, spawn.z as f64 + 0.5);
                    self.drawing.camera = SkyCamera::at(x, y, z, 1.62);
                }
                ClientboundPacket::KeepAlive { id } => {
                    let _ = connection.send(ServerboundPacket::KeepAlive { id });
                }
                ClientboundPacket::SetTime { time, .. } => self.level_time = time,
                ClientboundPacket::Disconnect { reason } => {
                    tracing::warn!("disconnected: {reason}");
                    self.connection = None;
                    self.running = false;
                    break;
                }
                // The level, its entities and the player's own state are WP13's to handle.
                other => tracing::trace!("not handled yet: {}", pc_protocol::PacketInfo::name(&other)),
            }
        }
    }

    /// Draws a frame at partial tick `a`.
    pub fn render(&mut self, a: f32) {
        self.drawing.level.time = self.level_time;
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
                let target = RenderTarget::new((view, surface.format()), None, None, width, height);
                self.drawing.draw(&target, a);
                window.handle().pre_present_notify();
                self.gpu.queue.present(frame);
            }
            Output::Offscreen { frame, .. } => self.drawing.draw(frame, a),
        }
    }

    /// The last frame drawn offscreen; `None` when drawing to a window.
    pub fn read_frame(&self) -> Option<RgbaImage> {
        match &self.output {
            Output::Offscreen { target, .. } => Some(target.read(&self.gpu)),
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
            connection.close_after_flush();
        }
        if let Some(server) = self.server.take() {
            server.stop();
        }
        self.sound.destroy();
        self.running = false;
    }
}

impl Drawing {
    /// Draws the level's frame onto `target` (`GameRenderer.renderLevel`): the sky, the world, the clouds, and the
    /// scene laid onto the target.
    fn draw(&mut self, target: &RenderTarget, a: f32) {
        let rs = &mut self.rs;
        rs.begin_frame();
        rs.bind_target(target);
        rs.viewport(0, 0, target.width, target.height);
        let size = (target.width, target.height);
        let (scene, textures, level, camera) = (&mut self.scene, &mut self.textures, &self.level, &self.camera);
        let renderer = &mut self.game_renderer;
        renderer.begin(rs, scene, textures, level, camera, &self.view, &self.options, &NeutralLight, a, size);
        // WP14: the terrain draws here (LevelRenderer: cull, chunk updates, the terrain's layers). The world's light
        // (GameRenderer::world_light) already takes NeutralLight's place above.
        // WP13: the client's level and player give the sky its level, camera and view, and the options their values.
        // The frame is then GameRenderer's, for the player's CameraView, as crates/render/examples/entity_scene.rs
        // draws it: begin_frame, given a FrameWorld (the light volume, and the sun's shadow with the entities as
        // ShadowCasters); begin_eye; LevelRenderer's render_solid, render_entities and render_translucent; the cracks
        // and the outline; render_clouds; render_hand; finish_frame.
        renderer.finish(rs, scene, textures, level, camera, &self.options, a, true, true);
        rs.end_frame();
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        self.shutdown();
    }
}
