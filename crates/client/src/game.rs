//! `Client`: what `net.minecraft.client.Minecraft` was, minus the window's event loop, which is the driver's
//! ([`crate::app`]). Each frame runs the body of b1.7.3's `Minecraft.run()` loop: advance the timer, run the ticks that
//! are due, draw at the partial tick.
//!
//! It starts at the title screen, or opens the world (or joins the server) its configuration names. The menus ask for
//! a world through [`play::LevelRequest`]; the client then starts the world's integrated server with its
//! [`ServerLauncher`] and joins it ([`Client::open_level`]). It plays through [`play::Play`], the play half of
//! `Minecraft`: the client's level, the local player and the game mode. It draws the level through `GameRenderer`
//! ([`GameRenderer::render_level`]) from the local player's eyes, and the sky over the spawn point until the server
//! lets the player in. Over the level it draws the interface: the HUD, the open screen and its particles
//! (`GameRenderer.render`'s GUI half, [`Drawing::draw_gui`]).

pub mod play;

use crate::config::ClientConfig;
use crate::gui::connect_screen::ConnectScreen;
use crate::gui::gui::{DebugLines, HudFrame};
use crate::gui::join_multiplayer_screen::parse_address;
use crate::gui::screen_size_calculator::ScreenSizeCalculator;
use crate::gui::{GuiGpu, GuiGraphics};
use crate::level::LevelChange;
use crate::options::Options;
use crate::particle::{ParticleCamera, ParticleContext, ParticleEngine};
use crate::timer::Timer;
use crate::user::User;
use pc_assets::texture_pack::TexturePackRepository;
use pc_assets::{AssetError, Assets, RgbaImage};
use pc_audio::{BackgroundDownloader, SoundEngine, SoundOptions};
use pc_platform::Window;
use pc_protocol::{LocalServer, PROTOCOL_VERSION, ServerLauncher, ServerboundPacket, WorldSettings};
use pc_render::block_entity::BlockEntityRenderDispatcher;
use pc_render::entity::{EntityOptions, EntityRenderDispatcher};
use pc_render::font::Font;
use pc_render::game_renderer::{
    CameraMedium, CameraOptions, CameraView, FrameOptions, GameRenderer, LevelScene, SkyView,
};
use pc_render::gpu::{MatrixMode, RenderSystem, RenderTarget, SceneTarget};
use pc_render::item_in_hand_renderer::ItemInHandRenderer;
use pc_render::level_renderer::{LevelRenderer, TerrainOptions};
use pc_render::light::{LightView, SunShadow, WorldLight};
use pc_render::map_drawer::MapPicture;
use pc_render::particle::{NoParticles, ParticleLayers};
use pc_render::ptexture::AnimationContext;
use pc_render::sky::{NeutralLight, SkyCamera, SkyLevel, SkyLevelState, SkyOptions};
use pc_render::terrain::terrain_renderer::view_radius_chunks;
use pc_render::tesselator::Tesselator;
use pc_render::textures::Textures;
use pc_render::weather::weather_renderer::WeatherRenderer;
use pc_render::{Gpu, GpuError, OffscreenTarget, WindowSurface, colormap};
use pc_storage::{LevelStorageSource, McRegionLevelStorageSource};
use pc_world::dimension::Dimension;
use pc_world::entity::Entity;
use pc_world::locale::I18n;
use play::{LevelRequest, Play, PlayInput, SoundCall, TickFrame, WindowRequest};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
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

/// What draws the frame: the render system, the scene's picture, the textures, the level's renderer, the sun's shadow,
/// the game's renderer, the entities' renderers, the font and the weather. (b1.7.3: the parts of `Minecraft` that
/// `GameRenderer` and `LevelRenderer` drew with.)
pub struct Drawing {
    pub rs: RenderSystem,
    pub scene: SceneTarget,
    pub textures: Textures,
    pub renderer: LevelRenderer,
    pub shadow: SunShadow,
    pub game_renderer: GameRenderer,
    pub entities: EntityRenderDispatcher,
    pub block_entities: BlockEntityRenderDispatcher,
    /// The font, shared with play, which lays text out with it.
    pub font: Arc<Font>,
    pub t: Tesselator,
    pub weather: WeatherRenderer,
    /// The map in the hand, as the level has it this frame (`MapItem.getSavedData`).
    pub held_map: Option<MapPicture>,
    /// What the sky reads before there is a level: the world's seed and the server's clock, over the spawn point.
    pub waiting_sky: SkyLevelState,
    /// Where the sky is seen from before there is a player.
    pub waiting_camera: SkyCamera,
    pub options: SkyOptions,
    /// `options.gamma`: the Brightness option.
    pub gamma: f32,
    /// The interface's item renderer.
    pub gui_items: pc_render::entity::item::ItemRenderer,
    /// The interface's textures, with its placeholders.
    pub gui_textures: crate::gui::placeholders::GuiTextures,
    /// The depth buffer the interface draws with over the frame (OpenGL's default framebuffer had one), and its size.
    pub gui_depth: Option<(wgpu::TextureView, u32, u32)>,
    /// `fpsString`, for the debug screen.
    pub fps_string: String,
    /// Offscreen frames are pictures for tests and the harness: the vignette is drawn settled at the light round the
    /// player, as the Java harness drew its pictures after `GameRenderer.settleView()`.
    pub settle_vignette: bool,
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
    /// `lastActiveTime`: when the window last had the focus.
    last_active: Instant,
    title: String,
    /// The game's sound (WP20).
    sound: SoundEngine,
    /// `bgLoader`: the resource download thread, in a windowed game. It hands the sound files to `sound` as they come.
    downloader: Option<BackgroundDownloader>,
    /// Whether the sound follows the options' volumes: not offscreen, which plays with sound off as the Java harness
    /// did.
    sound_follows_options: bool,
    /// `GameRenderer.lastFrameTime`: when the last frame was drawn, for the power saver's frame limit.
    last_frame_time: Instant,
    /// Starts the integrated server of a world the menus open.
    launcher: ServerLauncher,
    /// The game's folder, where F2's screenshots go; `None` keeps no files.
    game_dir: Option<PathBuf>,
    /// `wasDown`: F2 was down last frame, so holding it takes one screenshot.
    screenshot_key_down: bool,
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
        launcher: ServerLauncher,
        title: String,
    ) -> Result<Self, ClientError> {
        let assets = Assets::locate()?;
        // `new Options(this, workingDirectory)`: the options, which also choose the language.
        let mut i18n = I18n::new();
        let options = Options::open(config.game_dir.as_deref(), &mut i18n.language);
        // `skins = new TexturePackRepository(this, workDir)`: the texture packs, the one the options chose selected.
        // The textures read the selected pack's files first; nothing else does, as in Java.
        let skins = TexturePackRepository::new(config.game_dir.as_deref(), &options.skin, &assets);
        let mut rs = RenderSystem::new(&gpu, &assets)?;
        let scene = SceneTarget::new(&gpu, &assets)?;
        let mut texture_assets = assets.clone();
        texture_assets.set_texture_pack(skins.selected().files());
        let mut textures = Textures::new(&rs, texture_assets);
        textures.set_anisotropy(options.anisotropy);
        textures.set_anaglyph(options.anaglyph3d);
        let mut game_renderer = GameRenderer::new(&mut rs, &assets)?;
        // The world's light lights the frame, in NeutralLight's place.
        game_renderer.world_light = Some(WorldLight::new());
        let shadow = SunShadow::new(&rs, &assets)?;
        // The level's renderer, the entities' renderers (the items' icons) and the particles register their textures
        // before the atlases are made; the colour maps come after.
        let renderer = LevelRenderer::new(&mut textures, terrain_options(&options));
        let entities = EntityRenderDispatcher::new(&mut textures);
        let particles = ParticleEngine::new(Some(&mut textures));
        textures.reload_atlases().map_err(|e| ClientError::Other(format!("the block atlas: {e}")))?;
        textures.add_game_animations();
        textures.reset_animations(0, &AnimationContext::default());
        colormap::load(&mut textures);
        game_renderer.item_in_hand = Some(ItemInHandRenderer::new(&mut textures));
        let mut font = Font::load(&assets, false);
        font.upload(&mut textures);
        let font = Arc::new(font);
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
            game_renderer,
            entities,
            block_entities: BlockEntityRenderDispatcher::new(),
            font,
            t: Tesselator::new(),
            weather: WeatherRenderer::new(),
            held_map: None,
            waiting_sky,
            waiting_camera: SkyCamera::at(0.5, 65.62, 0.5, 1.62),
            options: sky_options(&options),
            gamma: options.gamma,
            gui_textures: Default::default(),
            gui_items: Default::default(),
            gui_depth: None,
            fps_string: String::new(),
            settle_vignette: matches!(output, Output::Offscreen { .. }),
        };
        let mut sound = SoundEngine::new();
        // Offscreen runs take pictures for tests and the harness, which plays with sound off as the Java harness did.
        let offscreen = matches!(output, Output::Offscreen { .. });
        // `bgLoader = new BackgroundDownloader(workingDirectory, this)`: the windowed game fetches what the sound
        // folder lacks and adds each file as it comes. Otherwise the files already there are added at once.
        let downloader = (config.download_resources && !offscreen)
            .then(|| pc_audio::sound_folder::target(Some(assets.root())))
            .flatten()
            .and_then(|dir| {
                BackgroundDownloader::start(&dir)
                    .inspect_err(|e| {
                        tracing::warn!("cannot start the resource download thread in {}: {e}", dir.display())
                    })
                    .ok()
            });
        if downloader.is_none()
            && let Some(dir) = pc_audio::sound_folder::locate(Some(assets.root()))
        {
            sound.load_folder(&dir);
        }
        sound.init(if offscreen { SoundOptions::OFF } else { sound_options(&options) });
        let mut play = Play::new(User::new(config.world.username.clone()), config.connect.is_none());
        play.options = options;
        play.i18n = i18n;
        play.particles = Some(particles);
        play.font = drawing.font.clone();
        let (width, height) = match &output {
            Output::Window { window, .. } => (window.framebuffer_width(), window.framebuffer_height()),
            Output::Offscreen { target, .. } => (target.width, target.height),
        };
        play.width = width as i32;
        play.height = height as i32;
        if let Some(dir) = &config.game_dir {
            play.stats.open(dir, &config.world.username, &config.world.name);
        }
        play.game_dir = config.game_dir.clone();
        // `storageSource = new McRegionLevelStorageSource(new File(workDir, "saves"))`.
        play.level_source = config.game_dir.as_ref().map(|dir| McRegionLevelStorageSource::new(dir.join("saves")));
        play.skins = Some(skins);
        play.splashes = assets
            .find_class_resource("title/splashes.txt")
            .map(|bytes| crate::gui::title_screen::read_splashes(&bytes))
            .unwrap_or_default();
        let mut client = Self {
            timer: Timer::new(20.0),
            output,
            gpu,
            drawing,
            server: None,
            play,
            running: true,
            vsync: config.vsync,
            frames: 0,
            fps: 0,
            second_started: Instant::now(),
            last_active: Instant::now(),
            title,
            sound,
            downloader,
            sound_follows_options: !offscreen,
            last_frame_time: Instant::now(),
            launcher,
            game_dir: config.game_dir.clone(),
            screenshot_key_down: false,
        };
        // `setScreen(new ConnectScreen(this, connectToIp, connectToPort))` or `setScreen(new TitleScreen())`; or the
        // world the command line named, opened at once.
        if let Some(address) = &config.connect {
            let (host, port) = parse_address(address);
            let screen = ConnectScreen::new(&mut client.play, &host, port);
            client.play.open_screen(Some(Box::new(screen)));
        } else if config.title_screen {
            client.play.open_title_screen();
        } else {
            client.open_level(&config.world).map_err(ClientError::Server)?;
        }
        Ok(client)
    }

    /// `selectLevel(levelId, levelName, seed)`: leaves the level and the server the client is in, converts an Alpha
    /// world (b1.7.3 showed the conversion's progress; the log does here), starts the world's integrated server and
    /// joins it. Until the server sends the level the sky over the spawn point shows, where b1.7.3 drew its progress
    /// screen.
    pub fn open_level(&mut self, settings: &WorldSettings) -> Result<(), String> {
        // `setLevel(null)`.
        if let Some(mut connection) = self.play.connection.take() {
            connection.send_and_quit(ServerboundPacket::Disconnect { reason: "Quitting".into() });
        }
        if self.play.level.is_some() {
            self.play.set_level(None, None, None);
        }
        if let Some(server) = self.server.take() {
            server.stop();
        }
        if let Some(source) = &self.play.level_source
            && source.requires_conversion(&settings.name)
        {
            tracing::info!("converting the world {} to {}", settings.name, source.get_name());
            source.convert_level(&settings.name, &mut pc_world::progress::NoProgress);
        }
        let new_world =
            self.game_dir.as_ref().is_none_or(|dir| !dir.join("saves").join(&settings.name).join("level.dat").exists());
        let (server, link) = (self.launcher)(settings)?;
        server.set_view_distance(view_radius_chunks(self.play.options.view_distance));
        link.send(ServerboundPacket::Hello { protocol: PROTOCOL_VERSION, username: self.play.user.name.clone() })
            .map_err(|e| e.to_string())?;
        self.server = Some(server);
        self.play.singleplayer = true;
        self.play.stats.new_world = new_world;
        self.play.connect(Arc::new(link));
        if let Some(dimension) = Dimension::get_new(0, settings.seed) {
            let mut waiting_sky = SkyLevelState::new(dimension, settings.seed);
            waiting_sky.time = settings.start_time;
            self.drawing.waiting_sky = waiting_sky;
        }
        Ok(())
    }

    /// The worlds the menus asked for: each opened in turn. One that cannot be opened says why on the disconnected
    /// screen, from which the player goes back to the title screen.
    fn apply_level_requests(&mut self) {
        for request in std::mem::take(&mut self.play.level_requests) {
            let LevelRequest::Select(settings) = request;
            if let Err(e) = self.open_level(&settings) {
                tracing::error!("the world {} could not be opened: {e}", settings.name);
                self.play.set_screen(Some(play::Screen::Disconnected {
                    title: "connect.failed",
                    reason: "disconnect.genericReason".into(),
                    detail: e,
                }));
            }
        }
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
        if !self.begin_frame() {
            return;
        }
        for _ in 0..self.timer.ticks {
            self.tick();
        }
        self.finish_frame();
    }

    /// The frame up to its ticks: the window's size and focus, the pause, and the timer, whose `ticks` are then due.
    /// False when the window was closed. The test harness runs the ticks itself, in step with its server.
    pub fn begin_frame(&mut self) -> bool {
        if let Output::Window { window, .. } = &self.output {
            if window.should_close() {
                self.stop();
                return false;
            }
        }
        if let Output::Window { window, .. } = &self.output {
            // A minimised window has no pixels; the game keeps its last size until it is restored.
            let (w, h) = (window.framebuffer_width() as i32, window.framebuffer_height() as i32);
            if w > 0 && h > 0 && (w != self.play.width || h != self.play.height) {
                self.play.resize(w, h);
            }
        }
        if let Output::Window { window, .. } = &self.output {
            // `GameRenderer.render`: half a second without the focus opens the pause menu.
            if window.is_focused() {
                self.last_active = Instant::now();
            } else if self.last_active.elapsed().as_millis() > 500 {
                self.play.pause_game();
            }
        }
        self.play.update_pause();
        self.timer.advance_time();
        true
    }

    /// The frame after its ticks: the sound's listener, the level's light, the camera turned by the mouse, and the
    /// drawing at the timer's partial tick.
    pub fn finish_frame(&mut self) {
        let a = self.timer.a;
        self.add_downloaded_sounds();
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
        self.apply_option_changes();
        if let Output::Window { window, .. } = &self.output {
            self.play.mouse_x = window.mouse.x();
            self.play.mouse_y = window.mouse.y();
        }
        self.render(a);
        self.limit_frame_rate();
        self.count_frame();
    }

    /// Holds the world still for a picture, as the Java harness held its screenshots (`freeze on`, then
    /// `screenshot`), so that the picture shows the scene and not how long the game happened to run:
    /// - the animated textures (water, lava, fire, portals) start over from the same frame (`restartAnimations`);
    /// - the atmosphere settles: the clouds back where a new game has them, the torches' flicker still;
    /// - the view settles (`settleView`): the held item raised and every section faded in (the vignette is settled in
    ///   every offscreen frame);
    /// - the sky holds at `day_time` when one is given, as the harness's held time of day did (`applyDayTime`);
    /// - the particles go, as with `particles clear` in the Java scene (`setLevel`): falling leaves and smoke are never
    ///   in the same places in two runs.
    ///
    /// Then draw with [`Client::held_frame`]. Logs where the player stands, for the Java harness's `tp`.
    pub fn hold_for_picture(&mut self, day_time: Option<i64>) {
        // `restartAnimations()`: the harness's seed is 0, as at the start.
        let context = AnimationContext { world: self.play.animation_world() };
        self.drawing.textures.reset_animations(0, &context);
        if let Some(particles) = &mut self.play.particles {
            particles.set_level();
        }
        if let (Some(cl), Some(t)) = (&mut self.play.level, day_time) {
            cl.level.fixed_day_time = t;
            cl.level.sky_darken = crate::level::sky_darken(&cl.level, 1.0);
        }
        let d = &mut self.drawing;
        if let (Some(cl), Some(pose)) = (&self.play.level, self.play.camera(1.0)) {
            d.game_renderer.atmosphere.settle(cl as &dyn SkyLevel, &sky_camera(&pose), &d.options);
        }
        if let Some(p) = self.play.player_ref() {
            d.game_renderer.settle_view(p);
            let held = day_time.map_or(String::new(), |t| format!(", the sky held at {t}"));
            tracing::info!(
                "the picture: the player's feet at {} {} {}, yaw {}, pitch {}{held}",
                p.x,
                p.y - p.height_offset as f64,
                p.z,
                p.y_rot,
                p.x_rot
            );
        }
        d.renderer.settle_fades();
    }

    /// A frame of the world held still, as under the Java harness's freeze: no ticks, and everything drawn as of the
    /// last tick (partial tick 1). The light and the sections still catch up, as the harness let them before its
    /// screenshots.
    pub fn held_frame(&mut self) {
        if let Some(cl) = &mut self.play.level {
            cl.level.update_lights();
        }
        self.play.take_level_changes();
        self.render(1.0);
        self.count_frame();
    }

    /// What a change of the options asks of the sound and the textures (Java's `Options.set` and `toggle` called
    /// them). The renderer's own settings are read from the options every frame ([`Drawing::sync_with`]).
    fn apply_option_changes(&mut self) {
        let changes = self.play.options.take_changes();
        let options = &self.play.options;
        if changes.sound && self.sound_follows_options {
            self.sound.update_options(sound_options(options));
        }
        let textures = &mut self.drawing.textures;
        if changes.textures {
            textures.set_anaglyph(options.anaglyph3d);
            let pack = self.play.skins.as_ref().and_then(|skins| skins.selected().files());
            textures.assets_mut().set_texture_pack(pack);
            if let Err(e) = textures.reload_all() {
                tracing::warn!("the textures could not be loaded again: {e}");
            }
            // The interface's placeholders stand only where the pack has no file.
            self.drawing.gui_textures.clear();
        }
        if changes.block_atlas {
            textures.set_anisotropy(options.anisotropy);
            if let Err(e) = textures.reload_block_atlas() {
                tracing::warn!("the block atlas could not be built again: {e}");
            }
        }
    }

    /// The Performance option's power saver: at most 40 frames a second, slept out after each frame as
    /// `GameRenderer.render` did (with no level, 10 ms more when behind).
    fn limit_frame_rate(&mut self) {
        if self.play.options.fps_limit == 2 {
            let due = self.last_frame_time + std::time::Duration::from_nanos(1_000_000_000 / 40);
            let now = Instant::now();
            let ns = if due >= now { (due - now).as_nanos() as i64 } else { -((now - due).as_nanos() as i64) };
            let mut sleep_ms = ns / 1_000_000;
            if sleep_ms < 0 && self.play.level.is_none() {
                sleep_ms += 10;
            }
            if sleep_ms > 0 && sleep_ms < 500 {
                std::thread::sleep(std::time::Duration::from_millis(sleep_ms as u64));
            }
        }
        self.last_frame_time = Instant::now();
    }

    /// One client tick: the play half (input, the level, the server's packets, and the frame's parts of the tick at
    /// their places through the drawing), then the animated textures.
    pub fn tick(&mut self) {
        let input = match &mut self.output {
            Output::Window { window, .. } => {
                self.play.window_focused = window.is_focused();
                self.play.shift_down = window.keyboard.is_shift_down();
                for (i, down) in self.play.mouse_down.iter_mut().enumerate() {
                    *down = window.mouse.is_button_down(i as i32);
                }
                Some(PlayInput { keyboard: &mut window.keyboard, mouse: &mut window.mouse })
            }
            Output::Offscreen { .. } => None,
        };
        self.play.tick(input, &mut self.drawing);
        if !self.play.pause && !self.play.frozen {
            // `textures.tick()`: the water, lava, fire, portal, clock and compass.
            let context = AnimationContext { world: self.play.animation_world() };
            self.drawing.textures.tick(&context);
            if self.play.level.is_none() {
                self.tick_waiting_sky();
            }
        }
        self.apply_play_requests();
        self.apply_level_requests();
        if self.play.connection.is_none()
            && let Some(server) = self.server.take()
        {
            // The player left the level: its server saves the world and stops.
            server.stop();
        }
        if self.play.stop_requested {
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
        let mut reload_sound = false;
        for request in self.play.window_requests.drain(..) {
            let Output::Window { window, .. } = &mut self.output else { continue };
            match request {
                WindowRequest::GrabMouse => window.set_mouse_grabbed(true),
                WindowRequest::ReleaseMouse => window.set_mouse_grabbed(false),
                WindowRequest::ToggleFullscreen => {
                    let fullscreen = !window.is_fullscreen();
                    window.set_fullscreen(fullscreen);
                }
                WindowRequest::ReloadSound => reload_sound = true,
                WindowRequest::KeyRepeat(on) => window.keyboard.enable_repeat_events(on),
            }
        }
        if reload_sound {
            self.reload_sound();
        }
    }

    /// `Minecraft.fileDownloaded` for each file the resource download thread has ready.
    fn add_downloaded_sounds(&mut self) {
        if let Some(downloader) = &self.downloader {
            for (name, path) in downloader.downloaded() {
                self.sound.file_downloaded(&name, path);
            }
        }
    }

    /// `reloadSound` (F3+S): a new sound engine, given every file now in the sound folder.
    fn reload_sound(&mut self) {
        tracing::info!("FORCING RELOAD!");
        self.sound.destroy();
        self.sound = SoundEngine::new();
        let options = if self.sound_follows_options { sound_options(&self.play.options) } else { SoundOptions::OFF };
        self.sound.init(options);
        // `bgLoader.forceReload()`. Without the thread (the Java harness had none, and threw here) the folder is read
        // directly.
        let files = match &self.downloader {
            Some(downloader) => downloader.force_reload(),
            None => {
                let root = self.drawing.textures.assets().root().to_path_buf();
                pc_audio::sound_folder::locate(Some(&root))
                    .map(|dir| pc_audio::sound_folder::list(&dir))
                    .unwrap_or_default()
            }
        };
        for (name, path) in files {
            self.sound.file_downloaded(&name, path);
        }
    }

    /// The sky's tick over the spawn point while there is no level yet.
    fn tick_waiting_sky(&mut self) {
        let d = &mut self.drawing;
        let camera = d.waiting_camera;
        d.game_renderer.atmosphere.tick(&d.waiting_sky, &camera, &d.options);
        for s in d.game_renderer.atmosphere.take_sounds() {
            let (dx, dy, dz) = (s.x - camera.x, s.y - camera.y, s.z - camera.z);
            if pc_audio::in_hearing_range(dx * dx + dy * dy + dz * dz, s.volume) {
                self.sound.play(s.name, s.x as f32, s.y as f32, s.z as f32, s.volume, s.pitch);
            }
        }
    }

    /// Draws a frame at partial tick `a`, after `GameRenderer.renderLevel`'s `pick(a)`.
    pub fn render(&mut self, a: f32) {
        self.drawing.sync_with(&mut self.play);
        if let Some(server) = &self.server {
            server.set_view_distance(view_radius_chunks(self.play.options.view_distance));
        }
        self.play.pick(a);
        match &mut self.output {
            Output::Window { window, surface } => {
                if window.is_iconified() {
                    // Nothing to draw into; don't spin the CPU while minimised.
                    std::thread::sleep(std::time::Duration::from_millis(10));
                    return;
                }
                surface.resize(window.framebuffer_width(), window.framebuffer_height());
                // `window.setVsync(options.vsync)`, unless the command line turned it off.
                surface.set_vsync(self.vsync && self.play.options.vsync);
                let Some(frame) = surface.acquire(&self.gpu) else { return };
                let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
                let (width, height) = surface.size();
                let target = RenderTarget::new((view, surface.format()), None, None, width, height);
                self.drawing.draw(&target, a, &mut self.play);
                // `checkScreenshot()`: F2 going down saves the frame drawn, before it is shown.
                let f2 = window.keyboard.is_key_down(pc_platform::keys::KEY_F2);
                if f2 && !self.screenshot_key_down {
                    let message = if surface.can_read() {
                        let image = pc_render::gpu::read_texture(&self.gpu, &frame.texture, width, height);
                        crate::screenshot::grab(self.game_dir.as_deref(), &image, &self.play.i18n)
                    } else {
                        let reason = "this window's frames cannot be read back";
                        self.play.i18n.get_with("screenshot.failure", &[reason])
                    };
                    self.play.add_message(&message);
                }
                self.screenshot_key_down = f2;
                window.handle().pre_present_notify();
                self.gpu.queue.present(frame);
            }
            Output::Offscreen { frame, .. } => self.drawing.draw(frame, a, &mut self.play),
        }
    }

    /// Changes the drawing size, for the test harness's `resolution`: a new offscreen frame of that size at once, or a
    /// window asked for it (the game takes it up as the window changes).
    pub fn set_size(&mut self, width: u32, height: u32) {
        match &mut self.output {
            Output::Offscreen { target, frame } => {
                *target = OffscreenTarget::new(&self.gpu, width, height);
                *frame = RenderTarget::new(
                    (target.view.clone(), OffscreenTarget::FORMAT),
                    None,
                    None,
                    target.width,
                    target.height,
                );
                self.play.resize(width as i32, height as i32);
            }
            Output::Window { window, .. } => window.set_framebuffer_size(width, height),
        }
    }

    /// `handleMouseClick(button)`, as a click in play makes it: for the test harness's `click`.
    pub fn click(&mut self, button: i32) {
        self.play.handle_mouse_click(button, &mut self.drawing);
    }

    /// `settleView()`, for the test harness's pictures: the held item fully raised and every section faded in, as
    /// after standing still for a while. (The vignette of an offscreen frame is drawn settled already.)
    pub fn settle_view(&mut self) {
        if let Some(p) = self.play.player_ref() {
            self.drawing.game_renderer.settle_view(p);
        }
        self.drawing.renderer.settle_fades();
    }

    /// Builds the level's dirty sections round the camera until `deadline`, those in view only or all of them; for the
    /// test harness's settling. Returns how many are left.
    pub fn rebuild_dirty_chunks(&mut self, deadline: Instant, visible_only: bool) -> usize {
        let (Some(cl), Some(pose)) = (&self.play.level, self.play.camera(1.0)) else { return 0 };
        let camera =
            pc_render::level_renderer::TerrainCamera { pos: [pose.x, pose.y, pose.z], at: [pose.x, pose.y, pose.z] };
        self.drawing.renderer.rebuild_dirty_chunks(&cl.level, &camera, deadline, visible_only);
        self.drawing.renderer.count_dirty_chunks(visible_only)
    }

    /// The particles, with the level, the block atlas and how blocks are drawn: for the test harness's questions about
    /// chips and the wind.
    pub fn with_particles<R>(
        &mut self,
        f: impl FnOnce(
            &mut ParticleEngine,
            &pc_world::level::Level,
            &pc_render::texture::TextureAtlas,
            pc_render::terrain::block_renderer::MeshSettings,
        ) -> R,
    ) -> Option<R> {
        let cl = self.play.level.as_ref()?;
        let particles = self.play.particles.as_mut()?;
        let atlas = self.drawing.textures.get_block_atlas();
        let mesh = self.drawing.renderer.options().mesh_settings();
        Some(f(particles, &cl.level, atlas, mesh))
    }

    /// Makes at once the particles asked for since the last tick (`addParticle`, the chips of a broken block), as Java
    /// made them when asked: for the test harness, whose world may be held still with no particle tick to make them.
    pub fn make_particles_now(&mut self) {
        self.play.take_level_changes();
        let camera = match &self.play.camera_entity {
            Some(c) => Some([c.base().x, c.base().y, c.base().z]),
            None => self.play.player_ref().map(|p| [p.x, p.y, p.z]),
        };
        let ctx = ParticleContext { camera, ..self.drawing.particle_context() };
        if let (Some(cl), Some(particles)) = (&mut self.play.level, &mut self.play.particles) {
            particles.take_requests(&mut cl.level, &ctx);
        }
    }

    /// Brings the sky's easing straight to the weather now, as a frozen tick does (for the test harness's `freeze`).
    pub fn settle_atmosphere(&mut self) {
        let d = &mut self.drawing;
        let (Some(cl), Some(pose)) = (&self.play.level, self.play.camera(1.0)) else { return };
        let camera = sky_camera(&pose);
        d.game_renderer.atmosphere.settle(cl as &dyn SkyLevel, &camera, &d.options);
    }

    /// What draws the frame, for the test harness: the renderers, the textures and the sky.
    pub fn drawing(&self) -> &Drawing {
        &self.drawing
    }

    pub fn drawing_mut(&mut self) -> &mut Drawing {
        &mut self.drawing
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
            self.drawing.fps_string = format!("{} fps, {} chunk updates", self.fps, 0);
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
        if let Some(downloader) = &self.downloader {
            downloader.halt();
        }
        if let Some(server) = self.server.take() {
            server.stop();
        }
        self.sound.destroy();
        self.running = false;
    }
}

/// What the level's renderer reads of the options.
fn terrain_options(o: &Options) -> TerrainOptions {
    TerrainOptions {
        view_distance: o.view_distance,
        fancy_graphics: o.fancy_graphics,
        ambient_occlusion: o.ambient_occlusion,
        anaglyph_3d: o.anaglyph3d,
        chunk_fade: o.chunk_fade,
    }
}

/// What the sky reads of the options.
fn sky_options(o: &Options) -> SkyOptions {
    SkyOptions {
        light_pollution: o.light_pollution,
        view_distance: o.view_distance,
        anaglyph3d: o.anaglyph3d,
        fancy_graphics: o.fancy_graphics,
    }
}

/// The sound's volumes (`SoundEngine.updateOptions` read them from the options).
fn sound_options(o: &Options) -> SoundOptions {
    SoundOptions { sound: o.sound, music: o.music }
}

/// `GameRenderer.setupGuiScreen()`: GUI pixels across the window, from the top left, 1000 to 3000 deep, and the
/// depth cleared.
fn setup_gui_screen(rs: &mut RenderSystem, ssc: &ScreenSizeCalculator) {
    rs.clear(false, true);
    rs.matrix_mode(MatrixMode::Projection);
    rs.load_identity();
    rs.ortho(0.0, ssc.exact_width, ssc.exact_height, 0.0, 1000.0, 3000.0);
    rs.matrix_mode(MatrixMode::ModelView);
    rs.load_identity();
    rs.translate(0.0, 0.0, -2000.0);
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
        // The renderer reads the options as it draws, as Java's did; a change of the graphics, smooth lighting or
        // anaglyph builds every section again.
        play.options_changed = false;
        self.renderer.set_options(terrain_options(&play.options));
        self.options = sky_options(&play.options);
        self.gamma = play.options.gamma;
        if play.level_replaced {
            play.level_replaced = false;
            let level = play.level.as_ref().map(|cl| &cl.level);
            let at = play.camera(1.0).map(|pose| [pose.x, pose.y, pose.z]);
            self.renderer.set_level(&self.rs, &self.textures, level, at);
            self.weather.set_level();
        }
        // The effects screen's sky: the forced mist, aurora and wetness, and shooting stars.
        let atmosphere = &mut self.game_renderer.atmosphere;
        let sky = &mut play.sky_effects;
        if sky.changed {
            sky.changed = false;
            atmosphere.forced_mist = sky.forced_mist;
            atmosphere.forced_aurora = sky.forced_aurora;
            atmosphere.forced_wetness = sky.forced_wetness;
            atmosphere.apply_forced();
        }
        for seed in sky.shooting_stars.drain(..) {
            atmosphere.add_shooting_star(seed, 0.0);
        }
        let held = play.player_ref().and_then(|p| p.inventory.get_selected().cloned());
        self.held_map = match (&mut play.level, held) {
            (Some(cl), Some(stack)) => MapPicture::of_held(&mut cl.level, &stack),
            _ => None,
        };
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

    /// Draws the frame onto `target`: the level ([`Drawing::draw_level`]), then the interface over it
    /// ([`Drawing::draw_gui`]).
    fn draw(&mut self, target: &RenderTarget, a: f32, play: &mut Play) {
        self.draw_level(target, a, play);
        self.draw_gui(target, a, play);
        self.rs.end_frame();
    }

    /// With a level, `GameRenderer.renderLevel` from the local player's eyes; without one, the sky over the spawn
    /// point.
    fn draw_level(&mut self, target: &RenderTarget, a: f32, play: &mut Play) {
        let rs = &mut self.rs;
        rs.begin_frame();
        rs.bind_target(target);
        rs.viewport(0, 0, target.width, target.height);
        let size = (target.width, target.height);
        let player = play.player.and_then(|id| play.level.as_ref()?.level.entities.get(id));
        let (Some(cl), Some(player)) = (&play.level, player) else {
            let (scene, textures) = (&mut self.scene, &mut self.textures);
            let renderer = &mut self.game_renderer;
            renderer.camera_in = CameraMedium::Air;
            let (level, camera) = (&self.waiting_sky, &self.waiting_camera);
            let view = SkyView::default();
            renderer.begin(rs, scene, textures, level, camera, &view, &self.options, &NeutralLight, a, size);
            renderer.finish(rs, scene, textures, level, camera, &self.options, a, true, true);
            return;
        };
        let level = &cl.level;
        // The test harness's free camera, when it has one, else the player's eyes.
        let camera: &dyn Entity = play.camera_entity.as_deref().unwrap_or(player);
        let cam = CameraView::of_entity(camera, level, play.camera_entity.is_none());
        // The world's light seen from the player: the Brightness option, and the eyes under water or lava.
        if let Some(world_light) = &mut self.game_renderer.world_light {
            world_light.view =
                LightView { gamma: self.gamma, under_water: cam.under_water, under_lava: cam.under_lava };
        }
        // `gameMode.render(a)`: how far the block being dug has cracked.
        self.renderer.destroy_progress = play.game_mode.as_ref().map_or(0.0, |g| g.destroy_progress(a));
        play.gui.progress = self.renderer.destroy_progress;
        let b = camera.base();
        let particle_camera = ParticleCamera {
            x: b.x,
            y: b.y,
            z: b.z,
            x_old: b.x_old,
            y_old: b.y_old,
            z_old: b.z_old,
            y_rot: b.y_rot,
            x_rot: b.x_rot,
            under_water: cam.under_water,
        };
        let mut particle_frame = play.particles.as_mut().map(|p| p.frame(particle_camera, a));
        let mut no_particles = NoParticles;
        let particles: &mut dyn ParticleLayers = match &mut particle_frame {
            Some(frame) => frame,
            None => &mut no_particles,
        };
        let o = &play.options;
        let mesh = self.renderer.options().mesh_settings();
        let options = FrameOptions {
            camera: CameraOptions {
                bob_view: o.bob_view,
                third_person_view: o.third_person_view,
                fixed_camera: o.fixed_camera,
                hide_gui: o.hide_gui,
            },
            sky: self.options,
            entities: EntityOptions {
                third_person_view: o.third_person_view,
                gui_visible: !o.hide_gui,
                render_debug: o.render_debug,
                mesh,
            },
            clouds: !play.harness_view.hide_clouds,
            bloom: o.bloom,
        };
        let now_ms = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
        let scene = LevelScene {
            level,
            level_renderer: &mut self.renderer,
            textures: &mut self.textures,
            t: &mut self.t,
            font: &self.font,
            entities: &mut self.entities,
            block_entities: &mut self.block_entities,
            sun_shadow: Some(&mut self.shadow),
            particles,
            weather: Some((&mut self.weather, play.weather.tick)),
            camera,
            player: Some(player),
            hit_result: play.hit_result,
            map: self.held_map.as_ref().map(MapPicture::view),
            now_ms,
        };
        self.game_renderer.render_level(rs, &mut self.scene, scene, cl, &cam, &NeutralLight, &options, a, size);
    }

    /// `GameRenderer.render`'s GUI half: with a level, the HUD (unless F1 hid it and no screen is open); then the open
    /// screen and its particles over everything; drawn in GUI pixels (`setupGuiScreen`) over `target`, with a depth
    /// buffer of their own.
    fn draw_gui(&mut self, target: &RenderTarget, a: f32, play: &mut Play) {
        let gui_target = self.gui_target(target);
        let rs = &mut self.rs;
        rs.bind_target(&gui_target);
        rs.viewport(0, 0, target.width, target.height);
        let ssc = ScreenSizeCalculator::new(play.gui_scale(), play.width, play.height);
        setup_gui_screen(rs, &ssc);
        rs.disable_fog();
        rs.disable_cull();
        rs.set_world_lighting(false);
        // The frame's alpha stays the level's (opaque): the vignette's blending would clear it, which a window ignores
        // but a picture shows.
        rs.color_mask(true, true, true, false);
        let (w, h) = (ssc.get_width(), ssc.get_height());
        let (xm, ym) = play
            .harness_view
            .gui_mouse
            .unwrap_or((play.mouse_x * w / play.width.max(1), play.mouse_y * h / play.height.max(1)));
        let hud = self.hud_frame(play, a);
        let mesh = self.renderer.options().mesh_settings();
        let gpu = GuiGpu {
            rs: &mut self.rs,
            textures: &mut self.textures,
            t: &mut self.t,
            entities: &mut self.entities,
            block_entities: &mut self.block_entities,
            items: &mut self.gui_items,
            mesh,
            gui_textures: &mut self.gui_textures,
        };
        let g = &mut GuiGraphics::new(&self.font, gpu);
        if play.level.is_none() && play.screen.is_none() && play.progress.active {
            play.progress.render(g, play.gui_scale(), play.width, play.height);
        }
        if play.level.is_some() && (!play.options.hide_gui || play.screen.is_some()) {
            let mut gui = std::mem::take(&mut play.gui);
            if self.settle_vignette {
                gui.settle_vignette(hud.luminance);
            }
            gui.render(play, g, &hud, a, play.screen.is_some());
            play.gui = gui;
        }
        if play.screen.is_some() {
            g.clear_depth();
            play.with_screen(|s, mc| {
                s.render(mc, g, xm, ym, a);
                s.base().particles.render(g, a);
            });
        }
        // `Minecraft.run` drew the popup after the game renderer's frame.
        if !play.harness_view.hide_toasts {
            let mut popup = std::mem::take(&mut play.achievement_popup);
            popup.render(play, g);
            play.achievement_popup = popup;
        }
        // Leave the state as the level's frame expects it.
        let rs = &mut self.rs;
        rs.color_mask(true, true, true, true);
        rs.enable_cull();
        rs.enable_depth_test();
        rs.disable_blend();
        rs.color(1.0, 1.0, 1.0, 1.0);
    }

    /// The target the interface draws into: `target`'s colour with a depth buffer of the same size.
    fn gui_target(&mut self, target: &RenderTarget) -> RenderTarget {
        let format = pc_render::gpu::scene_target::DEPTH_FORMAT;
        let (w, h) = (target.width, target.height);
        if self.gui_depth.as_ref().is_none_or(|(_, dw, dh)| (*dw, *dh) != (w, h)) {
            let texture = self.rs.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("gui depth"),
                size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            self.gui_depth = Some((texture.create_view(&Default::default()), w, h));
        }
        let depth = self.gui_depth.as_ref().map(|(view, _, _)| (view.clone(), format));
        RenderTarget::new((target.color.clone(), target.formats.color), None, depth, w, h)
    }

    /// What the HUD reads of the frame: fancy graphics, how bright the light round the player looks, and the debug
    /// screen's lines while it shows.
    fn hud_frame(&self, play: &Play, a: f32) -> HudFrame {
        let mut hud = HudFrame { fancy_graphics: self.options.fancy_graphics, ..HudFrame::default() };
        let (Some(cl), Some(p)) = (&play.level, play.player_ref()) else { return hud };
        let light = pc_world::entity::entity::entity_get_light_color(p, &cl.level);
        let _ = a;
        hud.luminance = match &self.game_renderer.world_light {
            Some(world_light) => world_light.luminance(light),
            None => pc_render::entity::world_light::luminance(light, &NeutralLight),
        };
        if play.options.render_debug {
            let particles = play.particles.as_ref().map_or(0, |p| p.count_particles());
            hud.debug = Some(DebugLines {
                fps: self.fps_string.clone(),
                stats1: self.renderer.gather_stats1(),
                stats2: self.renderer.gather_stats2(),
                stats3: format!("P: {particles}. T: All: {}", cl.level.entities.len()),
                stats4: String::new(),
                light_volume: self.renderer.light_volume().gather_stats(),
                sun_shadow: self.shadow.gather_stats(),
                memory: [String::new(), String::new()],
            });
        }
        hud
    }

    /// `GameRenderer.tick`'s sky: the atmosphere moves on, and the thunder it makes is played where it is heard
    /// (`LevelRenderer.playSound`).
    fn tick_sky(&mut self, play: &mut Play) {
        let (Some(cl), Some(pose)) = (&play.level, play.camera(1.0)) else { return };
        let camera = sky_camera(&pose);
        let atmosphere = &mut self.game_renderer.atmosphere;
        if play.frozen {
            // A world held still is drawn as if the weather had settled, so pictures repeat.
            atmosphere.settle(cl as &dyn SkyLevel, &camera, &self.options);
            return;
        }
        atmosphere.tick(cl as &dyn SkyLevel, &camera, &self.options);
        for s in atmosphere.take_sounds() {
            let (dx, dy, dz) = (s.x - camera.x, s.y - camera.y, s.z - camera.z);
            if pc_audio::in_hearing_range(dx * dx + dy * dy + dz * dz, s.volume) {
                let (x, y, z) = (s.x as f32, s.y as f32, s.z as f32);
                play.sounds.push(SoundCall::Play {
                    name: s.name.to_string(),
                    x,
                    y,
                    z,
                    volume: s.volume,
                    pitch: s.pitch,
                });
            }
        }
    }
}

impl TickFrame for Drawing {
    /// `gameRenderer.tick()`: the camera's easing and the item in hand; the snow's columns and the rain round the
    /// camera; and the sky.
    fn tick_game_renderer(&mut self, play: &mut Play) {
        // Rain falls with the world: while the test harness holds the world still, the drops hang where they are.
        let world_moving = !play.frozen;
        let player = play.player_ref().map(|p| p as &dyn Entity);
        self.game_renderer.tick(player, world_moving);
        // Where the snow and rain fall round: the camera's place (the test harness's free camera, or the player).
        let camera = match &play.camera_entity {
            Some(c) => Some([c.base().x, c.base().y, c.base().z]),
            None => play.player_ref().map(|p| [p.x, p.y, p.z]),
        };
        let fancy = self.options.fancy_graphics;
        if let (Some(cl), Some(particles), Some(camera)) = (&mut play.level, &mut play.particles, camera) {
            play.weather.tick(&mut cl.level, &mut self.weather.snow_fall, particles, camera, fancy, world_moving);
        }
        self.tick_sky(play);
    }

    fn particle_context(&self) -> ParticleContext<'_> {
        ParticleContext {
            wind: Some(&self.game_renderer.atmosphere.air),
            camera: None,
            block_atlas: Some(self.textures.get_block_atlas()),
            mesh: self.renderer.options().mesh_settings(),
        }
    }

    fn item_placed(&mut self) {
        if let Some(hand) = &mut self.game_renderer.item_in_hand {
            hand.item_placed();
        }
    }

    fn item_used(&mut self) {
        if let Some(hand) = &mut self.game_renderer.item_in_hand {
            hand.item_used();
        }
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        self.shutdown();
    }
}
