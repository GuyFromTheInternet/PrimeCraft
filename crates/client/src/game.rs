//! `Client`: what `net.minecraft.client.Minecraft` was, minus the window's event loop, which is the driver's
//! ([`crate::app`]). Each frame runs the body of b1.7.3's `Minecraft.run()` loop: advance the timer, run the ticks that
//! are due, draw at the partial tick.
//!
//! It joins its integrated server (or another server) and plays through [`play::Play`], the play half of
//! `Minecraft`: the client's level, the local player and the game mode. It draws the level the way WP14 and WP16 laid
//! out ([`Drawing::draw`]), and the sky over the spawn point until the server lets the player in. The screens, the
//! options and the GUI (WP19) and `GameRenderer` (WP17) arrive with their packages.

pub mod play;

use crate::config::ClientConfig;
use crate::level::LevelChange;
use crate::timer::Timer;
use crate::user::User;
use pc_assets::{AssetError, Assets, RgbaImage};
use pc_audio::{SoundEngine, SoundOptions};
use pc_platform::Window;
use pc_protocol::{LocalServer, PROTOCOL_VERSION, ServerLauncher, ServerboundPacket};
use pc_render::gpu::{RenderSystem, RenderTarget, SceneTarget};
use pc_render::level_renderer::{LevelRenderer, TerrainCamera, TerrainOptions};
use pc_render::light::{LightView, SunShadow};
use pc_render::ptexture::AnimationContext;
use pc_render::sky::frame::{CameraMedium, SkyFrame, SkyView};
use pc_render::sky::{NeutralLight, SkyCamera, SkyLevel, SkyLevelState, SkyOptions};
use pc_render::textures::Textures;
use pc_render::{Gpu, GpuError, OffscreenTarget, WindowSurface, colormap};
use pc_world::dimension::Dimension;
use play::{Play, PlayInput, Screen, SoundCall, WindowRequest};
use std::sync::Arc;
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

/// What draws the frame: the render system, the scene's picture, the textures, the level's renderer, the sun's shadow
/// and the sky. (b1.7.3: the parts of `Minecraft` that `GameRenderer` and `LevelRenderer` drew with.)
struct Drawing {
    rs: RenderSystem,
    scene: SceneTarget,
    textures: Textures,
    renderer: LevelRenderer,
    shadow: SunShadow,
    sky: SkyFrame,
    /// What the sky reads before there is a level: the world's seed and the server's clock, over the spawn point.
    waiting_sky: SkyLevelState,
    /// Where the sky is seen from before there is a player.
    waiting_camera: SkyCamera,
    options: SkyOptions,
    /// `options.gamma`. WP19: the Brightness option.
    gamma: f32,
}

pub struct Client {
    pub timer: Timer,
    output: Output,
    gpu: Gpu,
    drawing: Drawing,
    server: Option<Box<dyn LocalServer>>,
    /// The play half of `Minecraft`: the level, the player, the game mode and the connection.
    pub play: Play,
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
        let mut textures = Textures::new(&rs, assets.clone());
        let mut sky = SkyFrame::new(&mut rs, &assets)?;
        // WP16: the world's light lights the frame, in NeutralLight's place.
        sky.world_light = Some(pc_render::light::WorldLight::new());
        let shadow = SunShadow::new(&rs, &assets)?;
        // The level's renderer registers its block textures before the atlas is made; the colour maps come after.
        let renderer = LevelRenderer::new(&mut textures, TerrainOptions::default());
        textures.reload_atlases().map_err(|e| ClientError::Other(format!("the block atlas: {e}")))?;
        textures.add_game_animations();
        textures.reset_animations(0, &AnimationContext::default());
        colormap::load(&mut textures);
        let dimension =
            Dimension::get_new(0, config.world.seed).ok_or_else(|| ClientError::Other("no overworld".into()))?;
        let mut waiting_sky = SkyLevelState::new(dimension, config.world.seed);
        waiting_sky.time = config.world.start_time;
        let drawing = Drawing {
            rs,
            scene,
            textures,
            renderer,
            shadow,
            sky,
            waiting_sky,
            waiting_camera: SkyCamera::at(0.5, 65.62, 0.5, 1.62),
            options: SkyOptions::default(),
            gamma: 0.0,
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
        let mut play = Play::new(User::new(config.world.username.clone()), config.connect.is_none());
        if let Some(dir) = &config.game_dir {
            play.stats.open(dir, &config.world.username, &config.world.name);
        }
        play.connect(Arc::new(connection));
        Ok(Self {
            timer: Timer::new(20.0),
            output,
            gpu,
            drawing,
            server: Some(server),
            play,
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
        self.play.player.is_some()
    }

    pub fn stop(&mut self) {
        self.running = false;
    }

    /// One pass of b1.7.3's `Minecraft.run()` loop: the ticks that are due, the sound's listener, the level's light,
    /// the camera turned by the mouse, and the frame.
    pub fn frame(&mut self) {
        if let Output::Window { window, .. } = &self.output {
            if window.should_close() {
                self.stop();
                return;
            }
        }
        self.play.update_pause();
        self.timer.advance_time();
        for _ in 0..self.timer.ticks {
            self.tick();
        }
        let a = self.timer.a;
        self.sound.update(self.play.listener_pose().as_ref(), a);
        if let Some(cl) = &mut self.play.level {
            cl.level.update_lights();
        }
        self.play.take_level_changes();
        let mouse = match &mut self.output {
            Output::Window { window, .. } => Some(&mut window.mouse),
            Output::Offscreen { .. } => None,
        };
        self.play.turn(mouse);
        self.render(a);
        self.count_frame();
    }

    /// One client tick: the play half (input, the level, the server's packets), then the frame's parts of the tick.
    pub fn tick(&mut self) {
        let input = match &mut self.output {
            Output::Window { window, .. } => {
                self.play.window_focused = window.is_focused();
                Some(PlayInput { keyboard: &mut window.keyboard, mouse: &mut window.mouse })
            }
            Output::Offscreen { .. } => None,
        };
        self.play.tick(input);
        if !self.play.pause {
            // `textures.tick()`: the water, lava, fire, portal, clock and compass.
            let context = AnimationContext { world: self.play.animation_world() };
            self.drawing.textures.tick(&context);
            // `gameRenderer.tick()`'s atmosphere.
            self.tick_sky();
        }
        self.apply_play_requests();
        if let Some(Screen::Disconnected { title, reason, detail }) = &self.play.screen {
            // WP19: the disconnected screen, and the title screen after it.
            tracing::warn!("{title}: {reason} {detail}");
            self.running = false;
        }
    }

    /// The sounds and the window changes play asked for.
    fn apply_play_requests(&mut self) {
        for s in self.play.sounds.drain(..) {
            match s {
                SoundCall::Play { name, x, y, z, volume, pitch } => self.sound.play(&name, x, y, z, volume, pitch),
                SoundCall::Ui { name, volume, pitch } => self.sound.play_ui(&name, volume, pitch),
                SoundCall::Streaming { name, x, y, z } => self.sound.play_streaming(name.as_deref(), x, y, z, 1.0, 1.0),
                SoundCall::MusicTick => self.sound.play_music_tick(),
            }
        }
        for request in self.play.window_requests.drain(..) {
            let Output::Window { window, .. } = &mut self.output else { continue };
            match request {
                WindowRequest::GrabMouse => window.set_mouse_grabbed(true),
                WindowRequest::ReleaseMouse => window.set_mouse_grabbed(false),
                WindowRequest::ToggleFullscreen => {
                    let fullscreen = !window.is_fullscreen();
                    window.set_fullscreen(fullscreen);
                }
                // WP20: the sound engine started again.
                WindowRequest::ReloadSound => {}
            }
        }
    }

    /// The sky's tick (`GameRenderer.tick`'s `atmosphere.tick()`), and the thunder it makes played where it is heard
    /// (`LevelRenderer.playSound`).
    fn tick_sky(&mut self) {
        let d = &mut self.drawing;
        let (level, camera): (&dyn SkyLevel, SkyCamera) = match (&self.play.level, self.play.camera(1.0)) {
            (Some(cl), Some(pose)) => (cl, sky_camera(&pose)),
            _ => (&d.waiting_sky, d.waiting_camera),
        };
        d.sky.atmosphere.tick(level, &camera, &d.options);
        for s in d.sky.atmosphere.take_sounds() {
            let (dx, dy, dz) = (s.x - camera.x, s.y - camera.y, s.z - camera.z);
            if pc_audio::in_hearing_range(dx * dx + dy * dy + dz * dz, s.volume) {
                self.sound.play(s.name, s.x as f32, s.y as f32, s.z as f32, s.volume, s.pitch);
            }
        }
    }

    /// Draws a frame at partial tick `a`.
    pub fn render(&mut self, a: f32) {
        self.drawing.sync_with(&mut self.play);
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
                self.drawing.draw(&target, a, &self.play);
                window.handle().pre_present_notify();
                self.gpu.queue.present(frame);
            }
            Output::Offscreen { frame, .. } => self.drawing.draw(frame, a, &self.play),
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
                let time = self.play.level.as_ref().map_or(0, |cl| cl.level.get_time());
                window.set_title(&format!(
                    "{} | {} fps | server {:.1} tps, {:.2} ms/tick | time {}",
                    self.title, self.fps, status.tps, status.mspt, time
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
        // `Minecraft.destroy`: the stats first.
        self.play.stats.save_now();
        if let Some(mut connection) = self.play.connection.take() {
            // `MultiPlayerLevel.disconnect`.
            connection.send_and_quit(ServerboundPacket::Disconnect { reason: "Quitting".into() });
        }
        if let Some(server) = self.server.take() {
            server.stop();
        }
        self.sound.destroy();
        self.running = false;
    }
}

/// The sky's camera: the player's place this tick and the tick before, and its eyes' height.
fn sky_camera(pose: &play::CameraPose) -> SkyCamera {
    SkyCamera {
        x: pose.x,
        y: pose.y,
        z: pose.z,
        xo: pose.x_old,
        zo: pose.z_old,
        y_old: pose.y_old,
        head_height: pose.head_height,
    }
}

impl Drawing {
    /// Brings the level's renderer up to date with play: a new level, the options, and the level's block changes.
    fn sync_with(&mut self, play: &mut Play) {
        if play.options_changed {
            play.options_changed = false;
            let options = TerrainOptions { view_distance: play.options.view_distance, ..self.renderer.options() };
            self.renderer.set_options(options);
            self.options.view_distance = play.options.view_distance;
        }
        if play.level_replaced {
            play.level_replaced = false;
            let level = play.level.as_ref().map(|cl| &cl.level);
            let at = play.camera(1.0).map(|pose| [pose.x, pose.y, pose.z]);
            self.renderer.set_level(&self.rs, &self.textures, level, at);
        }
        let Some(cl) = &play.level else {
            play.render_changes.clear();
            return;
        };
        for change in play.render_changes.drain(..) {
            match change {
                LevelChange::TileChanged { x, y, z } => self.renderer.tile_changed(x, y, z),
                LevelChange::TilesDirty { x0, y0, z0, x1, y1, z1 } => {
                    self.renderer.set_tiles_dirty(x0, y0, z0, x1, y1, z1)
                }
                LevelChange::FallingBlockMoved { x, y, z } => self.renderer.falling_block_moved(&cl.level, x, y, z),
                _ => {}
            }
        }
    }

    /// Draws the frame onto `target`: with a level, the steps WP14 and WP16 set out (docs/WORK_PACKAGES.md, WP13):
    /// the world's light from the player, the terrain prepared, the sky, the light volume, the sun's shadow, the
    /// terrain, the clouds. Without one, the sky over the spawn point. WP17's `GameRenderer` takes this over, with the
    /// light volume and the shadow before the sky, as the Java had them.
    fn draw(&mut self, target: &RenderTarget, a: f32, play: &Play) {
        let rs = &mut self.rs;
        rs.begin_frame();
        rs.bind_target(target);
        rs.viewport(0, 0, target.width, target.height);
        let size = (target.width, target.height);
        let (scene, textures) = (&mut self.scene, &mut self.textures);
        let (Some(cl), Some(pose)) = (&play.level, play.camera(a)) else {
            self.sky.camera_in = CameraMedium::Air;
            let (level, camera) = (&self.waiting_sky, &self.waiting_camera);
            let view = SkyView::default();
            self.sky.begin(rs, scene, textures, level, camera, &view, &self.options, &NeutralLight, a, size);
            self.sky.finish(rs, scene, textures, level, camera, &self.options, a, true, true);
            rs.end_frame();
            return;
        };
        let level = &cl.level;
        // 1. The world's light seen from the player: the Brightness option, and the eyes under water or lava.
        if let Some(world_light) = &mut self.sky.world_light {
            world_light.view =
                LightView { gamma: self.gamma, under_water: pose.under_water, under_lava: pose.under_lava };
        }
        self.sky.camera_in = match (pose.under_water, pose.under_lava) {
            (true, _) => CameraMedium::Water,
            (_, true) => CameraMedium::Lava,
            _ => CameraMedium::Air,
        };
        let [x, y, z] = pose.at(a);
        let terrain_camera = TerrainCamera { pos: [pose.x, pose.y, pose.z], at: [x, y, z] };
        let camera = sky_camera(&pose);
        let view = SkyView { y_rot: pose.y_rot, x_rot: pose.x_rot, fov: pose.fov };
        // 2. The terrain's sections follow the camera.
        self.renderer.prepare_frame(rs, textures, level, &terrain_camera);
        // 3. The sky.
        self.sky.begin(rs, scene, textures, cl, &camera, &view, &self.options, &NeutralLight, a, size);
        // 4. The light round the camera; 5. the sun's shadow; 6. the frame's uniforms sent.
        self.renderer.light_volume_mut().update(rs, level, x, y, z, a);
        let sky = !level.dimension.has_ceiling;
        if let Err(e) = self.shadow.render(rs, &mut self.renderer, textures, &self.sky.atmosphere, sky, x, y, z, a) {
            tracing::warn!("the sun's shadow: {e}");
        }
        rs.upload_frame();
        // 7. The terrain.
        if let Err(e) = self.renderer.render_level(rs, scene, textures, level, &terrain_camera, 0) {
            tracing::warn!("the terrain: {e}");
        }
        // WP17: the entities, the particles, the rain, the block outline and the item in hand.
        // WP18: the particles through `render_level_with(.., &mut particles.frame(camera, a))`, then the rain and the
        // snow (`WeatherRenderer::render_weather`) before `finish`. docs/reports/WP18.md has the ticks' calls.
        // 8. The clouds, and the picture laid onto the target.
        self.sky.finish(rs, scene, textures, cl, &camera, &self.options, a, true, true);
        rs.end_frame();
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        self.shutdown();
    }
}
