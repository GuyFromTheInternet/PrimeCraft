//! The play half of `net.minecraft.client.Minecraft`: the client's level, the local player, the game mode and the
//! connection, and the client tick that runs them in b1.7.3's order ([`Play::tick`]).
//!
//! [`Play`] needs no window, GPU or sound card: it queues what it plays ([`Play::sounds`]) and what the level's
//! renderer must hear ([`Play::render_changes`]), and the frame ([`crate::game`]) passes them on. What its tick asks of
//! the frame's side (`gameRenderer.tick()`, the item in hand, the wind and the block atlas for the particles) goes
//! through a [`TickFrame`]; tests pass [`NoFrame`]. Tests drive it over an in-memory link.
//!
//! The open screen is a [`gui::Screen`] ([`Play::screen`]); [`Screen`] names the screens play opens by itself, and
//! [`Play::set_screen`] makes them ([`gui::screen_for`]). [`Play::open_screen`] is Java's `setScreen`. Play also holds
//! the HUD ([`Play::gui`]) and the font the interface measures text with. The options are WP19b's [`Options`], with
//! the game's language ([`I18n`]).
//!
//! Where b1.7.3's singleplayer and multiplayer clients differed:
//! - **pausing**: a pause screen stops singleplayer's world ([`ServerboundPacket::Pause`] to the client's own server);
//!   a client of another server never pauses, as b1.7.3's multiplayer did not;
//! - **the clock** runs at fast time's pace between the server's time packets, as singleplayer's level did;
//! - **rain and thunder** keep the last tick's levels for drawing between ticks, as singleplayer's level did
//!   ([`ClientLevel::tick_weather`]).
//!
//! The client hears its level's listener calls after the call that made them, not inside it
//! ([`ClientLevel::take_changes`]): a sound or a level event's random pitch is drawn from the level's random a little
//! later than b1.7.3 drew it. Only sounds and particles read those draws.

use crate::connection::ClientConnection;
use crate::gamemode::{Ctx, MultiPlayerGameMode};
use crate::gui::{self, gui::Gui, screen_size_calculator::ScreenSizeCalculator, slide_button::SliderOptions};
use crate::level::{ClientLevel, LevelChange};
use crate::mouse_handler::{MouseHandler, SmoothTurn};
use crate::options::{GameOption, Options};
use crate::particle::take_animation::TakeAnimationParticle;
use crate::particle::{ParticleContext, ParticleEngine};
use crate::player::{KeyboardInput, LocalPlayer, PlayerEvent};
use crate::stats::PlayStats;
use crate::user::User;
use crate::weather::Weather;
use pc_assets::texture_pack::TexturePackRepository;
use pc_audio::{ListenerPose, in_hearing_range};
use pc_core::phys::{HitResult, Vec3};
use pc_core::pos::BlockPos;
use pc_core::{EntityId, mth, randoms};
use pc_platform::{Keyboard, Mouse, MouseEvent, keys};
use pc_protocol::WorldSettings;
use pc_protocol::{ClientLink, ServerboundPacket};
use pc_render::font::Font;
use pc_render::textures::TextureId;
use pc_storage::McRegionLevelStorageSource;
use pc_world::block::blocks;
use pc_world::entity::mob::{mob_get_view_vector, mob_pick};
use pc_world::entity::player::Player;
use pc_world::entity::player::player::{get_bed_respawn_position, player_reset_pos};
use pc_world::entity::{Entity, Mob};
use pc_world::ids::block as tile;
use pc_world::item::ItemStack;
use pc_world::item::recording::RecordingItem;
use pc_world::item::registry::items;
use pc_world::level::Level;
use pc_world::locale::{I18n, Language};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

/// The screens play opens by name; [`gui::screen_for`] makes each. The open screen itself is a [`gui::Screen`], whose
/// `kind` says which of these it is.
#[derive(Clone, Debug, PartialEq)]
pub enum Screen {
    /// `ReceivingLevelScreen`: "Downloading terrain" until the server places the player.
    ReceivingLevel { tick_count: i32 },
    /// `PauseScreen`.
    Pause,
    /// `DeathScreen`.
    Death,
    /// `InBedScreen`.
    InBed,
    /// `InventoryScreen`: the inventory menu.
    Inventory,
    /// `ContainerScreen`: a chest's menu, the player's `container_menu`.
    Container,
    /// `CraftingScreen`: a workbench's menu, the player's `container_menu`.
    Crafting,
    /// `FurnaceScreen`: a furnace's menu, the player's `container_menu`.
    Furnace,
    /// `TrapScreen`: a dispenser's menu, the player's `container_menu`.
    Trap,
    /// `ChatScreen`.
    Chat,
    /// PrimeCraft's `EffectsScreen`.
    Effects,
    /// `TextEditScreen`: writing on the sign at this place.
    TextEdit { x: i32, y: i32, z: i32 },
    /// `DisconnectedScreen(title, reason, detail)`: language keys and the server's words.
    Disconnected { title: &'static str, reason: String, detail: String },
}

/// What the menus ask the client to start, which play cannot do itself: the client owns the server launcher.
#[derive(Clone, Debug)]
pub enum LevelRequest {
    /// `selectLevel(levelId, levelName, seed)`: the singleplayer world in `saves/<name>` (made with the seed if it is
    /// new), under its world name. The client leaves the level it is in, converts an Alpha world, starts the world's
    /// server and joins it ([`crate::game::Client`]).
    Select(WorldSettings),
}

/// A change of screen asked for while a screen was handling an event, made once the event is over.
pub enum ScreenRequest {
    /// `setScreen(screen)`.
    Set(Option<Box<dyn gui::Screen>>),
    /// `setScreen(new X(this, ...))`: a screen made with the one handling the event as the one to go back to. That
    /// screen is removed first, as `setScreen` removed it.
    WithParent(gui::screen::WithParent),
}

/// The options as the sliders see them: the game's [`Options`], with the language their labels are in.
pub struct OptionSliders<'a> {
    pub options: &'a mut Options,
    pub language: &'a Language,
}

impl SliderOptions for OptionSliders<'_> {
    fn set(&mut self, option: i32, value: f32) {
        if let Some(item) = GameOption::get_item(option) {
            self.options.set(item, value);
        }
    }

    fn get_message(&self, option: i32) -> String {
        GameOption::get_item(option).map(|item| self.options.get_message(item, self.language)).unwrap_or_default()
    }

    fn get_progress_value(&self, option: i32) -> f32 {
        GameOption::get_item(option).map_or(0.0, |item| self.options.get_progress_value(item))
    }
}

/// A sound for the sound engine, in the order play made them.
#[derive(Clone, Debug, PartialEq)]
pub enum SoundCall {
    /// `soundEngine.play`: at a place, already within hearing.
    Play { name: String, x: f32, y: f32, z: f32, volume: f32, pitch: f32 },
    /// `soundEngine.playUI`: at the ear.
    Ui { name: String, volume: f32, pitch: f32 },
    /// `soundEngine.playStreaming`: a record at a place, or the record stopped (`None`).
    Streaming { name: Option<String>, x: f32, y: f32, z: f32 },
    /// `soundEngine.playMusicTick`: the game mode's tick, which may start a piece of music.
    MusicTick,
}

/// What play asks of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowRequest {
    GrabMouse,
    ReleaseMouse,
    ToggleFullscreen,
    /// F3+S: the sound engine starts again.
    ReloadSound,
    /// `Keyboard.enableRepeatEvents(on)`: a held key types again and again, as text lines want.
    KeyRepeat(bool),
}

/// The camera entity (the local player) as the frame sees it: its place this tick and the tick before
/// (`xOld`, kept by the level's tick), its turn at the partial tick, and what its eyes are in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraPose {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub x_old: f64,
    pub y_old: f64,
    pub z_old: f64,
    pub y_rot: f32,
    pub x_rot: f32,
    /// `getHeadHeight()`.
    pub head_height: f32,
    /// `GameRenderer.getFov(a)` without the speed's widening (the frame's is `GameRenderer::get_fov`).
    pub fov: f32,
    pub under_water: bool,
    pub under_lava: bool,
}

impl CameraPose {
    /// The place at the partial tick (`xOld + (x - xOld) * a`).
    pub fn at(&self, a: f32) -> [f64; 3] {
        let a = a as f64;
        [
            self.x_old + (self.x - self.x_old) * a,
            self.y_old + (self.y - self.y_old) * a,
            self.z_old + (self.z - self.z_old) * a,
        ]
    }
}

/// What play's tick asks of the frame's side, at its places in `Minecraft.tick`: the client's drawing
/// ([`crate::game`]), or [`NoFrame`].
pub trait TickFrame {
    /// `gameRenderer.tick()`, before the level's tick while not paused: the camera's easing and the item in hand, the
    /// snow and the rain round the camera ([`Play::weather`]), and the sky.
    fn tick_game_renderer(&mut self, play: &mut Play);

    /// What the particles read of the frame's side: the wind they drift in, the block atlas blocks break into chips
    /// of, and how blocks are drawn. Play fills in the camera.
    fn particle_context(&self) -> ParticleContext<'_>;

    /// `itemInHandRenderer.itemPlaced()`: a block went from the stack in hand.
    fn item_placed(&mut self);

    /// `itemInHandRenderer.itemUsed()`.
    fn item_used(&mut self);
}

/// No frame: play by itself, as tests run it. The particles tick in still air and break blocks into no chips.
pub struct NoFrame;

impl TickFrame for NoFrame {
    fn tick_game_renderer(&mut self, _play: &mut Play) {}

    fn particle_context(&self) -> ParticleContext<'_> {
        ParticleContext::default()
    }

    fn item_placed(&mut self) {}

    fn item_used(&mut self) {}
}

/// The test harness's digging, called in place of the attack button: true while it digs.
pub type DigHook = Box<dyn FnMut(&mut Play, &mut dyn TickFrame) -> bool>;

/// The keyboard and mouse a tick reads.
pub struct PlayInput<'a> {
    pub keyboard: &'a mut Keyboard,
    pub mouse: &'a mut Mouse,
}

/// See the module docs.
pub struct Play {
    pub user: User,
    /// The player's settings (`options.txt`).
    pub options: Options,
    /// The game's text in the options' language.
    pub i18n: I18n,
    /// The client runs its own server: a pause screen pauses it.
    pub singleplayer: bool,
    /// The game mode is creative's (WP11 and WP19 decide when).
    pub creative: bool,
    pub level: Option<ClientLevel>,
    /// The local player's id in the level (`minecraft.player`, also `cameraTargetPlayer`).
    pub player: Option<EntityId>,
    pub game_mode: Option<MultiPlayerGameMode>,
    pub connection: Option<ClientConnection>,
    /// `screen`: the open screen. While one handles an event it is out of here ([`Play::with_screen`]).
    pub screen: Option<Box<dyn gui::Screen>>,
    /// How many screen events are under way, and the changes of screen they asked for.
    screen_busy: u32,
    screen_requests: Vec<ScreenRequest>,
    /// `gui`: the HUD.
    pub gui: Gui,
    /// `progressRenderer`: the screen between levels, drawn while there is neither a level nor a screen.
    pub progress: gui::progress_renderer::ProgressRenderer,
    /// `achievementPopup`: the toast for an achievement taken, or the inventory's hint.
    pub achievement_popup: gui::achievement_popup::AchievementPopup,
    /// The font the interface lays text out with: the client's, or the placeholder glyphs (with b1.7.3's widths)
    /// without one.
    pub font: Arc<Font>,
    /// `width`, `height`: the window's size in pixels.
    pub width: i32,
    pub height: i32,
    /// Where the mouse is in the window, in pixels from its top left, and which buttons are held; and whether Shift
    /// is held. The client sets them as the window tells it; the harness may set them itself.
    pub mouse_x: i32,
    pub mouse_y: i32,
    pub mouse_down: [bool; 3],
    pub shift_down: bool,
    /// `minecraft.stop()`: the player asked to leave the game.
    pub stop_requested: bool,
    /// The sky's forced values and shooting stars the effects screen asks of the client's atmosphere.
    pub sky_effects: gui::effects_screen::SkyEffects,
    /// The effects screen's page and page of items, kept from one opening to the next.
    pub effects_tabs: gui::effects_screen::EffectsTabs,
    /// `pause`: a singleplayer world stands still.
    pub pause: bool,
    /// `hitResult`: what the crosshair is on.
    pub hit_result: Option<HitResult>,
    pub mouse_grabbed: bool,
    /// Whether the window has the focus: the mouse is only grabbed then. False offscreen, as under the Java harness.
    pub window_focused: bool,
    pub mouse_handler: MouseHandler,
    smooth_turn: SmoothTurn,
    /// `ticks`: the client's ticks.
    pub ticks: i32,
    miss_time: i32,
    last_click_tick: i32,
    recheck_player_in: i32,
    last_tick_time: Option<Instant>,
    /// What the level's renderer must hear, in order: block changes and falling blocks.
    pub render_changes: Vec<LevelChange>,
    /// The level changed: the renderer and the sky take the new one.
    pub level_replaced: bool,
    /// The view distance changed (the fog key): the renderer takes the options again.
    pub options_changed: bool,
    pub sounds: Vec<SoundCall>,
    pub window_requests: Vec<WindowRequest>,
    /// `particleEngine`: the particles in the level. None for play without a frame (tests), as the reference programs
    /// ran b1.7.3's client without one; the client sets it.
    pub particles: Option<ParticleEngine>,
    /// `GameRenderer.tick`'s weather: the rain's splashes round the camera, and the ticks its streaks scroll by.
    pub weather: Weather,
    /// `stats`: the player's stats, and the achievements for the popup.
    pub stats: PlayStats,
    /// The game's folder (`Minecraft.workDir`): `saves/`, `texturepacks/`, `screenshots/`. `None` keeps no files.
    pub game_dir: Option<PathBuf>,
    /// `storageSource`: the worlds in the game folder's `saves/`, for the world list. `None` without a game folder.
    pub level_source: Option<McRegionLevelStorageSource>,
    /// `skins`: the texture packs. `None` without a client (tests); the client sets it.
    pub skins: Option<TexturePackRepository>,
    /// The texture packs' icons as the texture pack screen uploaded them, by pack id (`TexturePack.textureId`).
    pub texture_pack_icons: HashMap<String, TextureId>,
    /// The title screen's splashes (`/title/splashes.txt`): its lines, trimmed, without the empty ones. Empty when
    /// the game has no such file, and the title screen then says "missingno", as Java's did.
    pub splashes: Vec<String>,
    /// The worlds the menus asked the client to open, in order.
    pub level_requests: Vec<LevelRequest>,
    /// The test harness holds the world still (`harness.isWorldFrozen()`): nothing in it moves, down to the clouds
    /// and the water. The server's packets are still read, so what the harness changes is seen.
    pub frozen: bool,
    /// The test harness digs a block itself: called in place of the attack button's `handleMouseDown(0, ...)`, it
    /// answers true while the harness digs (`harness.tickMining()`).
    pub dig_hook: Option<DigHook>,
    /// The test harness's free camera (`cameraTargetPlayer` when it was not the player): the frame is drawn from it,
    /// and the crosshair picks from it. `None` is the player's own eyes.
    pub camera_entity: Option<Box<dyn Entity>>,
    /// What the test harness holds on the frame.
    pub harness_view: HarnessView,
}

/// What the test harness holds on the frame: no clouds (they would hide what is built up through them), the GUI's
/// mouse at a place in GUI pixels instead of the real pointer, and no achievement pop-ups over a picture.
#[derive(Clone, Copy, Debug, Default)]
pub struct HarnessView {
    pub hide_clouds: bool,
    pub gui_mouse: Option<(i32, i32)>,
    pub hide_toasts: bool,
}

impl Play {
    pub fn new(user: User, singleplayer: bool) -> Self {
        Play {
            user,
            options: Options::new(),
            i18n: I18n::new(),
            singleplayer,
            creative: false,
            level: None,
            player: None,
            game_mode: None,
            connection: None,
            screen: None,
            screen_busy: 0,
            screen_requests: Vec::new(),
            gui: Gui::default(),
            progress: Default::default(),
            achievement_popup: Default::default(),
            font: Arc::new(Font::placeholder(false)),
            width: 854,
            height: 480,
            mouse_x: 0,
            mouse_y: 0,
            mouse_down: [false; 3],
            shift_down: false,
            stop_requested: false,
            sky_effects: Default::default(),
            effects_tabs: Default::default(),
            pause: false,
            hit_result: None,
            mouse_grabbed: false,
            window_focused: false,
            mouse_handler: MouseHandler::default(),
            smooth_turn: SmoothTurn::default(),
            ticks: 0,
            miss_time: 0,
            last_click_tick: 0,
            recheck_player_in: 0,
            last_tick_time: None,
            render_changes: Vec::new(),
            level_replaced: false,
            options_changed: false,
            sounds: Vec::new(),
            window_requests: Vec::new(),
            particles: None,
            weather: Weather::new(),
            stats: PlayStats::default(),
            game_dir: None,
            level_source: None,
            skins: None,
            texture_pack_icons: HashMap::new(),
            splashes: Vec::new(),
            level_requests: Vec::new(),
            frozen: false,
            dig_hook: None,
            camera_entity: None,
            harness_view: HarnessView::default(),
        }
    }

    /// Talks to the server over `link`, which has sent its hello.
    pub fn connect(&mut self, link: Arc<ClientLink>) {
        self.connection = Some(ClientConnection::new(link));
    }

    /// The link, while connected.
    pub fn link(&self) -> Option<Arc<ClientLink>> {
        self.connection.as_ref().map(|c| c.link().clone())
    }

    /// `isOnline`: a level is open, and it is another server's (`level.isClientSide`). The integrated server's level
    /// is the player's own, as b1.7.3's singleplayer level was, so T opens no chat in singleplayer.
    pub fn is_online(&self) -> bool {
        self.level.is_some() && !self.singleplayer
    }

    // ---- The local player and the entities -------------------------------------------------------------------------

    /// The local player, in the level.
    pub fn player_ref(&self) -> Option<&LocalPlayer> {
        let id = self.player?;
        self.level.as_ref()?.level.entities.get(id)?.downcast_ref::<LocalPlayer>()
    }

    /// Runs `f` on the local player, taken out of the level's arena, with the client level.
    pub fn with_player<R>(&mut self, f: impl FnOnce(&mut LocalPlayer, &mut ClientLevel) -> R) -> Option<R> {
        let id = self.player?;
        let cl = self.level.as_mut()?;
        let mut e = cl.level.entities.take(id)?;
        let r = e.downcast_mut::<LocalPlayer>().map(|p| f(p, cl));
        cl.level.entities.put_back(e);
        r
    }

    /// `getEntity(id)` of the connection: the local player, or an entity the server put.
    pub fn has_entity(&self, id: EntityId) -> bool {
        Some(id) == self.player || self.level.as_ref().is_some_and(|cl| cl.has_entity(id))
    }

    /// The entity [`Play::has_entity`] finds.
    pub fn entity_ref(&self, id: EntityId) -> Option<&dyn Entity> {
        if !self.has_entity(id) {
            return None;
        }
        self.level.as_ref()?.level.entities.get(id)
    }

    /// Runs `f` on the entity [`Play::has_entity`] finds, taken out of the arena (or its grave), with the level.
    pub fn with_entity<R>(&mut self, id: EntityId, f: impl FnOnce(&mut dyn Entity, &mut Level) -> R) -> Option<R> {
        if !self.has_entity(id) {
            return None;
        }
        self.level.as_mut()?.level.with_entity(id, f)
    }

    /// Runs `f` with the game mode's context: the link, the level and the player taken out of it.
    pub fn with_game_mode<R>(&mut self, f: impl FnOnce(&mut MultiPlayerGameMode, &mut Ctx) -> R) -> Option<R> {
        let link = self.link();
        let mut game_mode = self.game_mode.take()?;
        let r = self.with_player(|player, cl| {
            let mut ctx = Ctx { link: link.as_deref(), level: &mut cl.level, player };
            f(&mut game_mode, &mut ctx)
        });
        self.game_mode = Some(game_mode);
        r
    }

    // ---- Levels, players and screens --------------------------------------------------------------------------------

    /// `setLevel(level)`, a multiplayer client's: the local player moves into the new level, or a new one is made
    /// there under `player_id` (the server's id for it), facing north, with the keyboard's input. `None` closes the
    /// level and forgets the player.
    pub fn set_level(
        &mut self,
        level: Option<ClientLevel>,
        player_id: Option<EntityId>,
        link: Option<Arc<ClientLink>>,
    ) {
        self.stats.save_now();
        // `progressRenderer.progressStart(message)` and `progressStage("")`: a multiplayer level's message is empty.
        self.progress.progress_start("");
        pc_world::progress::ProgressListener::progress_stage(&mut self.progress, "");
        self.sounds.push(SoundCall::Streaming { name: None, x: 0.0, y: 0.0, z: 0.0 });
        let mut old = self.level.take();
        self.level_replaced = true;
        let Some(mut new) = level else {
            self.player = None;
            self.hit_result = None;
            self.last_tick_time = None;
            return;
        };
        let moved = self.player.and_then(|id| old.as_mut()?.level.entities.take(id));
        let player: Box<dyn Entity> = match moved {
            Some(mut p) => {
                if let Some(pl) = p.as_player_mut() {
                    player_reset_pos(pl, &new.level);
                }
                p
            }
            None => {
                let mut p = LocalPlayer::new(&new.level, &self.user.name, link);
                if let Some(id) = player_id {
                    p.id = id;
                }
                player_reset_pos(&mut p, &new.level);
                if let Some(gm) = &self.game_mode {
                    gm.init_player(&mut p);
                }
                Box::new(p)
            }
        };
        let id = player.id();
        self.player = Some(id);
        if let Some(particles) = &mut self.particles {
            particles.set_level();
        }
        new.add_entity(player);
        self.level = Some(new);
        let keys = self.options.movement_keys();
        let game_mode = self.game_mode.clone();
        self.with_player(|p, _| {
            p.input = Box::new(KeyboardInput::new(keys));
            if let Some(gm) = &game_mode {
                gm.adjust_player(p);
            }
        });
        self.last_tick_time = None;
    }

    /// `respawnPlayer(skipBed, dimension)`: the player made again at the spawn point (or beside its bed), under its
    /// old id.
    pub fn respawn_player(&mut self, skip_bed: bool, dimension: i32) {
        let Some(cl) = &mut self.level else { return };
        let old = self.player.and_then(|id| cl.level.entities.get(id)?.downcast_ref::<LocalPlayer>());
        let mut respawn_pos = None;
        let mut pos = None;
        let mut has_bed = true;
        let mut bed_gone = false;
        if let Some(p) = old
            && !skip_bed
        {
            respawn_pos = p.get_respawn_position();
            if let Some(r) = respawn_pos {
                pos = get_bed_respawn_position(&cl.level, r);
                bed_gone = pos.is_none();
            }
        }
        if bed_gone {
            self.with_player(|p, _| p.display_client_message("tile.bed.notValid"));
        }
        let Some(cl) = &mut self.level else { return };
        let pos = match pos {
            Some(pos) => pos,
            None => {
                has_bed = false;
                cl.level.get_shared_spawn_pos()
            }
        };
        // `validateSpawn`: b1.7.3's client level put its spawn back at 8, 64, 8 until the server says.
        cl.level.set_spawn_pos(BlockPos::new(8, 64, 8));
        cl.level.remove_all_pending_entity_removals();
        let old_id = self.player.unwrap_or(EntityId(0));
        if self.player.is_some() {
            // It leaves at the next entity tick in b1.7.3; here when the new player takes its id, just below.
            cl.remove_entity(old_id);
        }
        let mut p = LocalPlayer::new(&cl.level, &self.user.name, self.connection.as_ref().map(|c| c.link().clone()));
        p.dimension = dimension;
        player_reset_pos(&mut p, &cl.level);
        if has_bed {
            p.set_respawn_position(respawn_pos);
            p.move_to(pos.x as f64 + 0.5, (pos.y as f32 + 0.1) as f64, pos.z as f64 + 0.5, 0.0, 0.0);
        }
        if let Some(gm) = &self.game_mode {
            gm.init_player(&mut p);
        }
        p.input = Box::new(KeyboardInput::new(self.options.movement_keys()));
        p.id = old_id;
        p.prepare_for_tick(&mut cl.level);
        if let Some(gm) = &self.game_mode {
            gm.adjust_player(&mut p);
        }
        cl.add_entity(Box::new(p));
        self.player = Some(old_id);
        // `prepareLevel("menu.respawning")` showed its progress while the level round the player loaded; the client's
        // level is the server's and loads nothing itself, so there is nothing to show.
        if self.screen_kind() == Some(Screen::Death) {
            self.set_screen(None);
        }
    }

    /// `setScreen` with a screen play names, made new ([`gui::screen_for`]): see [`Play::open_screen`].
    pub fn set_screen(&mut self, screen: Option<Screen>) {
        self.open_screen(screen.map(gui::screen_for));
    }

    /// `setScreen(screen)`: the open screen is removed; then with no screen and no level the title screen opens, and
    /// with a dead player the death screen. A screen frees the mouse and is laid out for the window; no screen grabs
    /// the mouse. Asked while a screen handles an event, it is done when the event is over.
    pub fn open_screen(&mut self, screen: Option<Box<dyn gui::Screen>>) {
        if self.screen_busy > 0 {
            self.screen_requests.push(ScreenRequest::Set(screen));
            return;
        }
        if self.screen.as_ref().is_some_and(|s| s.is_error_screen()) {
            return;
        }
        if let Some(mut old) = self.screen.take() {
            self.screen_busy += 1;
            old.removed(self);
            self.screen_busy -= 1;
        }
        self.show_screen(screen);
    }

    /// `setScreen(new X(this, ...))`: the open screen is removed and handed to `make`, which makes the screen to open
    /// with it as the one to go back to. Asked while a screen handles an event, that screen is the one handed over.
    pub fn open_screen_with_parent(
        &mut self,
        make: impl FnOnce(Box<dyn gui::Screen>) -> Box<dyn gui::Screen> + 'static,
    ) {
        self.screen_requests.push(ScreenRequest::WithParent(Box::new(make)));
        self.apply_screen_requests();
    }

    /// `setScreen`'s part after the old screen's `removed()`.
    fn show_screen(&mut self, screen: Option<Box<dyn gui::Screen>>) {
        self.stats.save_now();
        let mut screen = screen;
        if screen.is_none() && self.level.is_none() && !self.is_joining() {
            screen = Some(gui::title_screen(self));
        } else if screen.is_none() && self.player_ref().is_some_and(|p| p.health <= 0) {
            screen = Some(gui::screen_for(Screen::Death));
        }
        if screen.as_ref().is_some_and(|s| s.is_title_screen()) {
            self.gui.clear_messages();
        }
        match screen {
            Some(mut s) => {
                self.release_mouse();
                let (w, h) = self.gui_size();
                self.screen_busy += 1;
                gui::screen::init_screen(&mut *s, self, w, h);
                self.screen_busy -= 1;
                self.screen = Some(s);
            }
            None => {
                self.screen = None;
                self.grab_mouse();
            }
        }
        self.apply_screen_requests();
    }

    /// Runs `f` on the open screen, which is out of play meanwhile; the changes of screen it asks for are made after
    /// it, in order. Nothing if no screen is open.
    pub fn with_screen<R>(&mut self, f: impl FnOnce(&mut dyn gui::Screen, &mut Play) -> R) -> Option<R> {
        let mut s = self.screen.take()?;
        self.screen_busy += 1;
        let r = f(&mut *s, self);
        self.screen_busy -= 1;
        self.screen = Some(s);
        self.apply_screen_requests();
        Some(r)
    }

    /// The changes of screen asked for during screen events, once none is under way.
    fn apply_screen_requests(&mut self) {
        while self.screen_busy == 0 && !self.screen_requests.is_empty() {
            match self.screen_requests.remove(0) {
                ScreenRequest::Set(screen) => self.open_screen(screen),
                ScreenRequest::WithParent(make) => {
                    let Some(mut old) = self.screen.take() else { continue };
                    self.screen_busy += 1;
                    old.removed(self);
                    self.screen_busy -= 1;
                    self.show_screen(Some(make(old)));
                }
            }
        }
    }

    /// Which of the screens play names is open, if any.
    pub fn screen_kind(&self) -> Option<Screen> {
        self.screen.as_ref()?.kind()
    }

    /// The window's size in GUI pixels, at the GUI's scale.
    pub fn gui_size(&self) -> (i32, i32) {
        let ssc = ScreenSizeCalculator::new(self.gui_scale(), self.width, self.height);
        (ssc.get_width(), ssc.get_height())
    }

    /// `options.guiScale`.
    pub fn gui_scale(&self) -> i32 {
        self.options.gui_scale
    }

    /// The options the sliders set: the game's [`Options`], labelled in the game's language.
    pub fn slider_options(&mut self) -> OptionSliders<'_> {
        OptionSliders { options: &mut self.options, language: &self.i18n }
    }

    /// A place in the window, in pixels, on `screen` (`Mouse.getEventX() * width / minecraft.width`).
    pub fn to_gui(&self, x: i32, y: i32, screen: &gui::ScreenBase) -> (i32, i32) {
        (x * screen.width / self.width.max(1), y * screen.height / self.height.max(1))
    }

    /// `resize(width, height)`: the window's new size; the open screen is laid out again.
    pub fn resize(&mut self, width: i32, height: i32) {
        self.width = width.max(1);
        self.height = height.max(1);
        let (w, h) = self.gui_size();
        self.with_screen(|s, mc| gui::screen::init_screen(s, mc, w, h));
    }

    /// The pause menu's "Save and quit to title" (with `award`, which counts it) and "Disconnect", and the death
    /// screen's "Title screen": the level is left and the title screen opens. b1.7.3's singleplayer saved its level
    /// here (`setLevel(null)`); the client leaves its server, which saves its world as it stops
    /// ([`Play::connection`] gone tells the client to stop it).
    pub fn leave_level(&mut self, award: bool) {
        if award
            && let Some(s) = &mut self.stats.player_stats
            && let Some(stat) = pc_world::stats::stats().get_stat(pc_world::stats::stats::LEAVE_GAME)
        {
            s.award(stat, 1);
        }
        if let Some(mut connection) = self.connection.take() {
            // `MultiPlayerLevel.disconnect`.
            connection.send_and_quit(ServerboundPacket::Disconnect { reason: "Quitting".into() });
        }
        self.set_level(None, None, None);
        self.open_title_screen();
    }

    /// `setScreen(new TitleScreen())`.
    pub fn open_title_screen(&mut self) {
        let title = gui::title_screen(self);
        self.open_screen(Some(title));
    }

    /// Whether the client is on its way into a level: a world asked for, or a server joined that has not sent the
    /// level yet. No screen then shows the sky (b1.7.3 drew its progress screen), not the title screen.
    pub fn is_joining(&self) -> bool {
        !self.level_requests.is_empty() || (self.connection.is_some() && self.level.is_none())
    }

    /// `selectLevel(levelId, levelName, seed)`: asks the client to open the singleplayer world in `saves/<level_id>`
    /// as `level_name`, made with `seed` if it is new ([`LevelRequest::Select`]).
    pub fn select_level(&mut self, level_id: &str, level_name: &str, seed: i64) {
        self.level_requests.push(LevelRequest::Select(WorldSettings {
            name: level_id.to_owned(),
            level_name: Some(level_name.to_owned()),
            seed,
            username: self.user.name.clone(),
            start_time: 0,
        }));
    }

    /// `runChatCommand(message)`: whether the client takes a message itself. PrimeCraft's took none.
    pub fn run_chat_command(&mut self, _message: &str) -> bool {
        false
    }

    /// `gui.addMessage(string)`: a line of chat.
    pub fn add_message(&mut self, message: &str) {
        let font = self.font.clone();
        self.gui.add_message(&font, message);
    }

    /// A click on a slot of the open menu's screen (`AbstractContainerScreen.mouseClicked`), with the left (0) or
    /// right (1) button; slot -999 is outside the window. The game mode makes it and tells the server. What the slot
    /// held, if anything. The container screens call it ([`gui::inventory::abstract_container_screen`]).
    pub fn click_slot(&mut self, slot: i32, button: i32, shift_down: bool) -> Option<ItemStack> {
        let p = self.player_ref()?;
        let container = p.container_menu.as_ref().map_or(0, |m| m.container_id);
        self.with_game_mode(|gm, ctx| gm.handle_inventory_mouse_click(ctx, container, slot, button, shift_down))
            .flatten()
    }

    /// A container screen's escape or inventory key: `player.closeContainer()`, and the screen closes at once.
    pub fn close_container(&mut self) {
        self.with_player(|p, cl| Player::close_container(p, &mut cl.level));
        self.take_player_events();
    }

    /// `grabMouse`: the window takes the cursor, while it has the focus.
    pub fn grab_mouse(&mut self) {
        if self.window_focused && !self.mouse_grabbed {
            self.mouse_grabbed = true;
            self.mouse_handler.grab();
            self.window_requests.push(WindowRequest::GrabMouse);
            self.set_screen(None);
            self.miss_time = 10000;
            self.last_click_tick = self.ticks + 10000;
        }
    }

    /// `releaseMouse`: the keys held come up and the cursor is free.
    pub fn release_mouse(&mut self) {
        if self.mouse_grabbed {
            self.with_player(|p, _| p.release_all_keys());
            self.mouse_grabbed = false;
            self.window_requests.push(WindowRequest::ReleaseMouse);
        }
    }

    /// `pauseGame`.
    pub fn pause_game(&mut self) {
        if self.screen.is_none() && self.screen_busy == 0 {
            self.set_screen(Some(Screen::Pause));
        }
    }

    /// The frame's `pause = !isOnline() && screen.isPauseScreen()`, where the client's own server stands in for
    /// singleplayer. Tells the server when it changes.
    pub fn update_pause(&mut self) {
        let pause = self.singleplayer && self.screen.as_ref().is_some_and(|s| s.is_pause_screen());
        if pause != self.pause {
            self.pause = pause;
            if let Some(c) = &self.connection {
                c.send(ServerboundPacket::Pause { paused: pause });
            }
        }
    }

    // ---- The tick ---------------------------------------------------------------------------------------------------

    /// `Minecraft.tick`'s play half, in its order, with `frame` for what it asks of the frame's side. The frame does
    /// the animated textures itself ([`Play::animation_world`], skipped while paused).
    pub fn tick(&mut self, mut input: Option<PlayInput<'_>>, frame: &mut dyn TickFrame) {
        self.ticks += 1;
        self.stats.tick();
        self.gui.tick();
        self.pick(1.0);
        if !self.pause && self.level.is_some() {
            self.with_game_mode(|gm, ctx| gm.tick(ctx));
            // `MultiPlayerGameMode.tick` ended with the music's tick.
            if self.game_mode.is_some() {
                self.sounds.push(SoundCall::MusicTick);
            }
        }

        if self.screen.is_none() && self.player.is_some() {
            let (health, sleeping) = self.player_ref().map_or((1, false), |p| (p.health, p.is_sleeping()));
            if health <= 0 {
                self.set_screen(None);
            } else if sleeping && self.level.is_some() {
                self.set_screen(Some(Screen::InBed));
            }
        } else if self.screen_kind() == Some(Screen::InBed) && !self.player_ref().is_some_and(|p| p.is_sleeping()) {
            self.set_screen(None);
        }
        if self.screen.is_some() {
            self.miss_time = 10000;
            self.last_click_tick = self.ticks + 10000;
        }
        if self.screen.is_some() {
            if let Some(input) = &mut input {
                self.screen_update_events(input);
            }
            self.with_screen(|s, mc| {
                s.base_mut().particles.tick();
                s.tick(mc);
            });
        }
        if self.level.is_none() {
            // `ConnectScreen.tick` read the connection until the level came: the client joined before play began.
            self.tick_connection();
        }

        if self.screen.as_ref().is_none_or(|s| s.base().pass_events) {
            self.tick_input(input.as_mut(), frame);
        }

        if self.level.is_some() {
            self.tick_level(frame);
        }
        self.take_level_changes();
        self.take_player_events();
        self.last_tick_time = Some(Instant::now());
    }

    /// `screen.updateEvents()`: the mouse's events, then the keyboard's, each to the open screen while one is.
    fn screen_update_events(&mut self, input: &mut PlayInput<'_>) {
        while input.mouse.next() {
            let event = MouseEvent {
                button: input.mouse.event_button(),
                state: input.mouse.event_button_state(),
                wheel: input.mouse.event_dwheel(),
                x: input.mouse.event_x(),
                y: input.mouse.event_y(),
            };
            self.shift_down = input.keyboard.is_shift_down();
            self.with_screen(|s, mc| s.mouse_event(mc, &event));
        }
        while let Some(event) = input.keyboard.next_event() {
            self.shift_down = input.keyboard.is_shift_down();
            self.with_screen(|s, mc| s.keyboard_event(mc, &event));
        }
    }

    /// `connection.tick()`.
    pub fn tick_connection(&mut self) {
        if let Some(mut c) = self.connection.take() {
            c.tick(self);
            if self.connection.is_none() {
                self.connection = Some(c);
            }
        }
    }

    /// The mouse and keys, when no screen is open.
    fn tick_input(&mut self, mut input: Option<&mut PlayInput<'_>>, frame: &mut dyn TickFrame) {
        if let Some(input) = &mut input {
            let recent = self.last_tick_time.is_none_or(|t| t.elapsed().as_millis() <= 200);
            while input.mouse.next() {
                if !recent {
                    continue;
                }
                let wheel = input.mouse.event_dwheel();
                if wheel != 0 {
                    self.with_player(|p, _| p.inventory.swap_paint(wheel));
                    if self.options.is_flying {
                        self.options.fly_speed += wheel.signum() as f32 * 0.25;
                    }
                }
                if self.screen.is_none() {
                    let (button, down) = (input.mouse.event_button(), input.mouse.event_button_state());
                    if !self.mouse_grabbed && down {
                        self.grab_mouse();
                    } else {
                        if button == 0 && down {
                            self.handle_mouse_click(0, frame);
                            self.last_click_tick = self.ticks;
                        }
                        if button == 1 && down {
                            self.handle_mouse_click(1, frame);
                            self.last_click_tick = self.ticks;
                        }
                        if button == 2 && down {
                            self.handle_grab_texture();
                        }
                    }
                } else {
                    let event = MouseEvent {
                        button: input.mouse.event_button(),
                        state: input.mouse.event_button_state(),
                        wheel,
                        x: input.mouse.event_x(),
                        y: input.mouse.event_y(),
                    };
                    self.with_screen(|s, mc| s.mouse_event(mc, &event));
                }
            }
        }
        if self.miss_time > 0 {
            self.miss_time -= 1;
        }
        if let Some(input) = &mut input {
            while let Some(event) = input.keyboard.next_event() {
                let key = event.key;
                let down = event.state != pc_platform::KeyState::Release;
                self.with_player(|p, _| p.set_key(key, down));
                if !down {
                    continue;
                }
                if key == keys::KEY_F11 {
                    self.window_requests.push(WindowRequest::ToggleFullscreen);
                    continue;
                }
                if self.screen.is_none() {
                    self.key_pressed(key, input.keyboard);
                } else {
                    self.with_screen(|s, mc| s.keyboard_event(mc, &event));
                }
                for i in 0..9 {
                    if key == keys::KEY_1 + i {
                        self.with_player(|p, _| p.inventory.selected = i);
                    }
                }
                if key == self.options.key(Options::KEY_FOG) {
                    let step = if input.keyboard.is_shift_down() { -1 } else { 1 };
                    self.options.toggle(GameOption::RenderDistance, step);
                    self.options_changed = true;
                }
            }
            if self.screen.is_none() {
                let held = self.ticks - self.last_click_tick >= 5 && self.mouse_grabbed;
                if input.mouse.is_button_down(0) && held {
                    self.handle_mouse_click(0, frame);
                    self.last_click_tick = self.ticks;
                }
                if input.mouse.is_button_down(1) && self.ticks - self.last_click_tick >= 5 && self.mouse_grabbed {
                    self.handle_mouse_click(1, frame);
                    self.last_click_tick = self.ticks;
                }
            }
        }
        let digging = match self.dig_hook.take() {
            Some(mut hook) => {
                let digging = hook(self, frame);
                self.dig_hook.get_or_insert(hook);
                digging
            }
            None => false,
        };
        if !digging {
            let down = self.screen.is_none()
                && input.as_ref().is_some_and(|i| i.mouse.is_button_down(0))
                && self.mouse_grabbed;
            self.handle_mouse_down(0, down, frame);
        }
    }

    /// The controls screen changed a binding: the player's keyboard input takes the new keys at once, as Java's
    /// `KeyboardInput` read the options' mappings as it went.
    pub fn update_key_mappings(&mut self) {
        let keys = self.options.movement_keys();
        self.with_player(|p, _| p.input = Box::new(KeyboardInput::new(keys)));
    }

    /// A key pressed with no screen open.
    fn key_pressed(&mut self, key: i32, keyboard: &Keyboard) {
        if key == keys::KEY_ESCAPE {
            self.pause_game();
        }
        if key == keys::KEY_A + 18 && keyboard.is_key_down(keys::KEY_F3) {
            self.window_requests.push(WindowRequest::ReloadSound);
        }
        if key == keys::KEY_F1 {
            self.options.hide_gui = !self.options.hide_gui;
        }
        if key == keys::KEY_F3 {
            self.options.render_debug = !self.options.render_debug;
        }
        if key == keys::KEY_F1 + 4 {
            self.options.third_person_view = !self.options.third_person_view;
        }
        if key == keys::KEY_F1 + 7 {
            self.options.smooth_camera = !self.options.smooth_camera;
        }
        if key == self.options.key(Options::KEY_INVENTORY) {
            self.set_screen(Some(Screen::Inventory));
        }
        if key == self.options.key(Options::KEY_EFFECTS) {
            self.set_screen(Some(Screen::Effects));
        }
        if key == self.options.key(Options::KEY_DROP) {
            self.with_player(|p, _| p.drop_item());
        }
        if self.is_online() && key == self.options.key(Options::KEY_CHAT) {
            self.set_screen(Some(Screen::Chat));
        }
    }

    /// The level's part of the tick: the player kept in the level, the entities, then the level's own tick with the
    /// server's packets in it, then the blocks' display ticks round the player.
    fn tick_level(&mut self, frame: &mut dyn TickFrame) {
        if let Some(id) = self.player {
            self.recheck_player_in += 1;
            if self.recheck_player_in == 30 {
                self.recheck_player_in = 0;
                if let Some(cl) = &mut self.level {
                    cl.ensure_added(id);
                }
            }
        }
        let Some(cl) = &mut self.level else { return };
        // `difficulty = options.difficulty`, then 3 for a level the server runs: the client's level hurts nothing
        // itself, and lightning on it lights fires as the server's does on hard.
        cl.level.difficulty = 3;
        if !self.pause {
            frame.tick_game_renderer(self);
        }
        // WP14: `levelRenderer.tick()`.
        let Some(cl) = &mut self.level else { return };
        let frozen = self.frozen;
        if !self.pause && !frozen {
            if cl.level.lightning_flash > 0 {
                cl.level.lightning_flash -= 1;
            }
            cl.level.tick_entities();
        }
        // `level.tick()`: a multiplayer client's ticks while paused too (its server does not stop). A world the
        // harness holds still only reads the server's packets.
        if !frozen {
            cl.tick_weather();
            cl.tick_before_packets();
        }
        self.tick_connection();
        if !frozen && let Some(cl) = &mut self.level {
            cl.tick_resets();
        }
        if !self.pause
            && !frozen
            && let Some(p) = self.player_ref()
        {
            let (x, y, z) = (mth::floor_f64(p.x), mth::floor_f64(p.y), mth::floor_f64(p.z));
            if let Some(cl) = &mut self.level {
                animate_tick(&mut cl.level, x, y, z);
            }
        }
        if !self.pause && !frozen {
            // What the level's ticks asked for (`LevelRenderer.addParticle`, the chips of `levelEvent`) is made
            // first, as Java made it as it was asked for, then the particles move on.
            self.take_level_changes();
            let ctx = self.particle_context(frame);
            if let (Some(cl), Some(particles)) = (&mut self.level, &mut self.particles) {
                particles.tick(&mut cl.level, &ctx);
            }
        }
    }

    /// The particles' context from `frame`, with the camera entity's place, where particles asked for by name are made
    /// within 16 blocks of.
    fn particle_context<'f>(&self, frame: &'f dyn TickFrame) -> ParticleContext<'f> {
        let camera = self.player_ref().map(|p| [p.x, p.y, p.z]);
        ParticleContext { camera, ..frame.particle_context() }
    }

    // ---- Clicks --------------------------------------------------------------------------------------------------

    /// `GameRenderer.pick(a)`: the block or entity under the crosshair, within reach. The client calls it each frame
    /// before it draws, and the tick at a = 1. (Java kept the entity found in `GameRenderer.hovered`, which nothing
    /// else read.)
    pub fn pick(&mut self, a: f32) {
        let Some(gm) = &self.game_mode else { return };
        let creative = gm.creative;
        let pick_range = gm.get_pick_range() as f64;
        let Some(cl) = &self.level else { return };
        // The crosshair is the camera's: the player's eyes, or the test harness's free camera.
        let p: &dyn Mob = match self.camera_entity.as_ref().and_then(|c| c.as_mob()) {
            Some(camera) => camera,
            None => match self.player.and_then(|id| cl.level.entities.get(id)?.downcast_ref::<LocalPlayer>()) {
                Some(p) => p,
                None => return,
            },
        };
        let level = &cl.level;
        let mut range = pick_range;
        self.hit_result = mob_pick(p, level, range, a);
        let from = p.mob().get_pos(a);
        let mut dist = range;
        if let Some(hit) = &self.hit_result {
            dist = hit.pos().distance_to(from);
        }
        if creative {
            range = 32.0;
        } else {
            if dist > 3.0 {
                dist = 3.0;
            }
            range = dist;
        }
        let pv = mob_get_view_vector(p, a);
        let to = from.add(pv.x * range, pv.y * range, pv.z * range);
        let mut hovered = None;
        let g = 1.0;
        let bb = p.base().bb.expand(pv.x * range, pv.y * range, pv.z * range).grow(g, g, g);
        let mut objects = Vec::new();
        level.get_entities_into(Some(p.base().id), &bb, &mut objects);
        let mut nearest = 0.0;
        for id in objects {
            let Some(e) = level.entities.get(id) else { continue };
            if !e.is_pickable() {
                continue;
            }
            let rr = e.get_pick_radius() as f64;
            let bb = e.base().bb.grow(rr, rr, rr);
            let clipped = bb.clip(from, to);
            if bb.contains(from) {
                if 0.0 < nearest || nearest == 0.0 {
                    hovered = Some((id, e.base()));
                    nearest = 0.0;
                }
            } else if let Some(hit) = clipped {
                let dd = from.distance_to(hit.pos());
                if dd < nearest || nearest == 0.0 {
                    hovered = Some((id, e.base()));
                    nearest = dd;
                }
            }
        }
        if let Some((entity, b)) = hovered
            && !creative
        {
            self.hit_result = Some(HitResult::Entity { entity, pos: Vec3::new(b.x, b.y, b.z) });
        }
    }

    /// `handleMouseDown(button, down)`: digging goes on while the left button is held on a block, and each blow
    /// knocks a chip off it.
    pub fn handle_mouse_down(&mut self, button: i32, down: bool, frame: &mut dyn TickFrame) {
        if self.game_mode.as_ref().is_none_or(|gm| gm.insta_build()) {
            return;
        }
        if !down {
            self.miss_time = 0;
        }
        if button != 0 || self.miss_time <= 0 {
            match self.hit_result {
                Some(HitResult::Tile { x, y, z, face, pos }) if down && button == 0 => {
                    self.with_game_mode(|gm, ctx| gm.continue_destroy_block(ctx, x, y, z, face));
                    // The chip flies from where the blow lands, under the crosshair.
                    let ctx = frame.particle_context();
                    if let (Some(cl), Some(particles), Some(atlas)) =
                        (&self.level, &mut self.particles, ctx.block_atlas)
                    {
                        particles.crack(&cl.level, atlas, ctx.mesh, x, y, z, face, Some(pos));
                    }
                }
                _ => {
                    if let Some(gm) = &mut self.game_mode {
                        gm.stop_destroy_block();
                    }
                }
            }
        }
    }

    /// `handleMouseClick(button)`: the left button swings and hits or starts digging; the right uses the block or the
    /// held item.
    pub fn handle_mouse_click(&mut self, button: i32, frame: &mut dyn TickFrame) {
        if button == 0 && self.miss_time > 0 {
            return;
        }
        if button == 0 {
            self.with_player(|p, _| p.swing());
        }
        let mut may_use = true;
        match self.hit_result {
            None => {
                if button == 0 && !self.game_mode.as_ref().is_some_and(|gm| gm.creative) {
                    self.miss_time = 10;
                }
            }
            Some(HitResult::Entity { entity, .. }) => {
                if button == 0 {
                    self.with_game_mode(|gm, ctx| gm.attack(ctx, entity));
                }
                if button == 1 {
                    self.with_game_mode(|gm, ctx| gm.interact(ctx, entity));
                }
            }
            Some(HitResult::Tile { x, y, z, face, .. }) => {
                if button == 0 {
                    self.with_game_mode(|gm, ctx| gm.start_destroy_block(ctx, x, y, z, face));
                } else {
                    let old_count = self.selected_count();
                    let had_item = old_count.is_some();
                    if self.with_game_mode(|gm, ctx| gm.use_item_on(ctx, x, y, z, face)) == Some(true) {
                        may_use = false;
                        self.with_player(|p, _| p.swing());
                    }
                    if !had_item {
                        return;
                    }
                    let count = self.selected_count();
                    if count == Some(0) {
                        self.with_player(|p, _| {
                            let slot = p.inventory.selected as usize;
                            p.inventory.items[slot] = None;
                        });
                    } else if count != old_count {
                        frame.item_placed();
                    }
                }
            }
        }
        if may_use && button == 1 && self.selected_count().is_some() {
            if self.with_game_mode(|gm, ctx| gm.use_item(ctx)) == Some(true) {
                frame.item_used();
            }
        }
    }

    /// The count of the stack held, if any.
    fn selected_count(&self) -> Option<i32> {
        self.player_ref()?.inventory.get_selected().map(|s| s.count)
    }

    /// `handleGrabTexture`: the middle button selects the hotbar slot that holds the block looked at.
    fn handle_grab_texture(&mut self) {
        let Some(hit) = self.hit_result else { return };
        // b1.7.3 read the hit's block even for an entity, whose `x`, `y` and `z` stayed 0.
        let (x, y, z) = match hit {
            HitResult::Tile { x, y, z, .. } => (x, y, z),
            HitResult::Entity { .. } => (0, 0, 0),
        };
        let Some(cl) = &self.level else { return };
        let t = grabbed_tile(cl.level.get_tile(x, y, z));
        self.with_player(|p, _| p.inventory.grab_texture(t));
    }

    // ---- What the tick made -----------------------------------------------------------------------------------------

    /// The level's listener calls since the last look: block changes for the renderer, sounds within hearing of the
    /// player, records, and level events, which play their sounds through the level again. The tick calls it; the
    /// frame calls it after the level's light, which marks blocks to draw again.
    pub fn take_level_changes(&mut self) {
        loop {
            let Some(cl) = &mut self.level else { return };
            let changes = cl.take_changes();
            if changes.is_empty() {
                return;
            }
            for change in changes {
                match change {
                    LevelChange::TileChanged { .. }
                    | LevelChange::TilesDirty { .. }
                    | LevelChange::FallingBlockMoved { .. } => self.render_changes.push(change),
                    LevelChange::Sound { name, x, y, z, volume, pitch } => {
                        self.play_sound(name, x, y, z, volume, pitch)
                    }
                    // `LevelRenderer.addParticle`: the engine makes it, within 16 blocks of the camera.
                    LevelChange::Particle { name, x, y, z, xa, ya, za } => {
                        if let Some(particles) = &self.particles {
                            particles.sink().add_particle(&name, x, y, z, xa, ya, za);
                        }
                    }
                    LevelChange::StreamingMusic { name, x, y, z } => {
                        if let Some(name) = &name {
                            self.gui.set_now_playing(&self.i18n, &format!("C418 - {name}"));
                        }
                        self.sounds.push(SoundCall::Streaming { name, x: x as f32, y: y as f32, z: z as f32 });
                    }
                    LevelChange::Event { kind, x, y, z, data, .. } => self.level_event(kind, x, y, z, data),
                }
            }
        }
    }

    /// `LevelRenderer.playSound`: within 16 blocks of the player (more for a loud sound).
    fn play_sound(&mut self, name: String, x: f64, y: f64, z: f64, volume: f32, pitch: f32) {
        let Some(p) = self.player_ref() else { return };
        let (dx, dy, dz) = (p.x - x, p.y - y, p.z - z);
        if in_hearing_range(dx * dx + dy * dy + dz * dz, volume) {
            self.sounds.push(SoundCall::Play { name, x: x as f32, y: y as f32, z: z as f32, volume, pitch });
        }
    }

    /// `LevelRenderer.levelEvent`: the sounds of doors, bows, fizz, records and broken blocks, a dispenser's smoke
    /// (2000) as particles, and the chips of a broken block (2001, `particleEngine.destroy`).
    fn level_event(&mut self, kind: i32, x: i32, y: i32, z: i32, data: i32) {
        let Some(cl) = &mut self.level else { return };
        let level = &mut cl.level;
        match kind {
            1000 => level.play_sound(x as f64, y as f64, z as f64, "random.click", 1.0, 1.0),
            1001 => level.play_sound(x as f64, y as f64, z as f64, "random.click", 1.0, 1.2),
            1002 => level.play_sound(x as f64, y as f64, z as f64, "random.bow", 1.0, 1.2),
            1003 => {
                let name = if randoms::random() < 0.5 { "random.door_open" } else { "random.door_close" };
                let pitch = level.random.next_float() * 0.1 + 0.9;
                level.play_sound(x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5, name, 1.0, pitch);
            }
            1004 => {
                let pitch = 2.6 + (level.random.next_float() - level.random.next_float()) * 0.8;
                let (fx, fy, fz) = (x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5);
                level.play_sound(fx as f64, fy as f64, fz as f64, "random.fizz", 0.5, pitch);
            }
            1005 => {
                let recording =
                    items().get(data).and_then(|item| item.downcast_ref::<RecordingItem>()).map(|r| r.recording);
                match recording {
                    Some(name) => level.play_streaming_music(name, x, y, z),
                    None => level.play_streaming_music("", x, y, z),
                }
            }
            // The smoke goes to the level's listener like any particle: the level's random is drawn as b1.7.3 drew
            // it, and the particle engine makes them from `take_level_changes`.
            2000 => {
                let xd = (data % 3 - 1) as f64;
                let zd = (data / 3 % 3 - 1) as f64;
                let xp = x as f64 + xd * 0.6 + 0.5;
                let yp = y as f64 + 0.5;
                let zp = z as f64 + zd * 0.6 + 0.5;
                for _ in 0..10 {
                    let r = &mut level.random;
                    let pow = r.next_double() * 0.2 + 0.01;
                    let x2 = xp + xd * 0.01 + (r.next_double() - 0.5) * zd * 0.5;
                    let y2 = yp + (r.next_double() - 0.5) * 0.5;
                    let z2 = zp + zd * 0.01 + (r.next_double() - 0.5) * xd * 0.5;
                    let xa = xd * pow + r.next_gaussian() * 0.01;
                    let ya = -0.03 + r.next_gaussian() * 0.01;
                    let za = zd * pow + r.next_gaussian() * 0.01;
                    level.add_particle("smoke", x2, y2, z2, xa, ya, za);
                }
            }
            2001 => {
                let tile_id = data & 0xFF;
                if tile_id > 0
                    && let Some(block) = blocks().get(tile_id)
                {
                    let sound = block.props().sound_type;
                    self.sounds.push(SoundCall::Play {
                        name: sound.get_break_sound().to_string(),
                        x: x as f32 + 0.5,
                        y: y as f32 + 0.5,
                        z: z as f32 + 0.5,
                        volume: (sound.get_volume() + 1.0) / 2.0,
                        pitch: sound.get_pitch() * 0.8,
                    });
                }
                // `particleEngine.destroy(x, y, z, data & 0xFF, data >> 8 & 0xFF)`, when the particles next take
                // their requests.
                if let Some(particles) = &self.particles {
                    particles.sink().level_event(kind, x, y, z, data);
                }
            }
            _ => {}
        }
    }

    /// What the local player and the game mode did for the rest of the client: sounds at the ear, the screen closed,
    /// messages, the digging's steps.
    pub fn take_player_events(&mut self) {
        let events = self.with_player(|p, _| std::mem::take(&mut p.events)).unwrap_or_default();
        for event in events {
            match event {
                PlayerEvent::PlayUi { name, volume, pitch } => {
                    self.sounds.push(SoundCall::Ui { name: name.to_string(), volume, pitch })
                }
                PlayerEvent::CloseScreen => self.set_screen(None),
                PlayerEvent::OpenScreen(screen) => self.set_screen(Some(screen)),
                PlayerEvent::ClientMessage(id) => {
                    let font = self.font.clone();
                    self.gui.display_client_message(&font, &self.i18n, &id);
                }
                // `LocalPlayer.take`: the item flies to the player.
                PlayerEvent::Took { item } => self.take_animation(item, self.player),
                PlayerEvent::AwardStat(stat, count) => self.stats.award_from_player(stat, count),
                PlayerEvent::InventoryHint => self.stats.inventory_hint(),
            }
        }
        // `achievementPopup.popup` for each achievement unlocked, and `popupDescription` for the inventory's hint.
        let key = keys::key_name(self.options.key(crate::options::Options::KEY_INVENTORY));
        self.achievement_popup.take_from(&mut self.stats, &self.i18n, &key);
        if let Some(gm) = &mut self.game_mode {
            for s in std::mem::take(&mut gm.sounds) {
                self.sounds.push(SoundCall::Play {
                    name: s.name.to_string(),
                    x: s.x,
                    y: s.y,
                    z: s.z,
                    volume: s.volume,
                    pitch: s.pitch,
                });
            }
        }
    }

    /// `particleEngine.add(new TakeAnimationParticle(level, item, taker, -0.5F))`: the item entity flies to its taker,
    /// while it is still to be found.
    pub fn take_animation(&mut self, item: EntityId, taker: Option<EntityId>) {
        let (Some(cl), Some(particles), Some(taker)) = (&self.level, &mut self.particles, taker) else { return };
        let Some(e) = cl.level.entities.get(item) else { return };
        let id = particles.next_id();
        particles.add(Box::new(TakeAnimationParticle::new(id, e.base(), taker, -0.5)));
    }

    // ---- The frame ---------------------------------------------------------------------------------------------------

    /// `GameRenderer.render`'s turning: while the mouse is grabbed, its movement turns the player. Each frame.
    pub fn turn(&mut self, mouse: Option<&mut Mouse>) {
        if !self.mouse_grabbed {
            return;
        }
        if let Some(mouse) = mouse {
            self.mouse_handler.poll(mouse);
        }
        let (handler, options) = (self.mouse_handler, self.options.turn_options());
        let mut smooth = std::mem::take(&mut self.smooth_turn);
        self.with_player(|p, _| crate::mouse_handler::turn(&handler, &options, &mut smooth, p));
        self.smooth_turn = smooth;
    }

    /// Where the local player's eyes are at the partial tick `a`, for the sound and the sky. The frame reads the
    /// player itself (`pc_render::game_renderer::CameraView::of_entity`), with its bobbing and hurt shake.
    pub fn camera(&self, a: f32) -> Option<CameraPose> {
        let cl = self.level.as_ref()?;
        let p: &dyn Entity = match &self.camera_entity {
            Some(camera) => &**camera,
            None => self.player_ref()?,
        };
        let level = &cl.level;
        let under_water = pc_world::entity::entity::entity_is_under_liquid(p, level, &pc_world::material::WATER);
        let under_lava = pc_world::entity::entity::entity_is_under_liquid(p, level, &pc_world::material::LAVA);
        // `getFov(a)`: narrower under water, closing in as a dead player falls.
        let mut fov = if under_water { 60.0 } else { 70.0 };
        if let Some(m) = p.as_mob().map(|m| m.mob())
            && m.health <= 0
        {
            let duration = m.death_time as f32 + a;
            fov /= (1.0 - 500.0 / (duration + 500.0)) * 2.0 + 1.0;
        }
        let head_height = p.get_head_height();
        let p = p.base();
        Some(CameraPose {
            x: p.x,
            y: p.y,
            z: p.z,
            x_old: p.x_old,
            y_old: p.y_old,
            z_old: p.z_old,
            y_rot: p.y_rot_o + (p.y_rot - p.y_rot_o) * a,
            x_rot: p.x_rot_o + (p.x_rot - p.x_rot_o) * a,
            head_height,
            fov,
            under_water,
            under_lava,
        })
    }

    /// Where the sound engine hears from: the player's place and turn now and a tick ago.
    pub fn listener_pose(&self) -> Option<ListenerPose> {
        let p = self.player_ref()?;
        Some(ListenerPose { xo: p.xo, yo: p.yo, zo: p.zo, x: p.x, y: p.y, z: p.z, y_rot_o: p.y_rot_o, y_rot: p.y_rot })
    }

    /// What the animated textures read of the world: the time of day, the dimension, the spawn and the player, for
    /// the clock and the compass.
    pub fn animation_world(&self) -> Option<pc_render::ptexture::WorldView> {
        let cl = self.level.as_ref()?;
        let p = self.player_ref()?;
        let spawn = cl.level.get_shared_spawn_pos();
        Some(pc_render::ptexture::WorldView {
            time_of_day: crate::level::time_of_day(&cl.level, 1.0),
            foggy: cl.level.dimension.foggy,
            spawn_x: spawn.x,
            spawn_z: spawn.z,
            player_x: p.x,
            player_z: p.z,
            player_y_rot: p.y_rot,
        })
    }
}

/// `Level.animateTick(x, y, z)`: a thousand places round the player, each block there asked for its display tick
/// (smoke, flames, drips, the portal's sound). Their particles reach the engine through the level's listener.
fn animate_tick(level: &mut Level, xt: i32, yt: i32, zt: i32) {
    let r = 16;
    let mut animate_random = randoms::create(0x414E_494D);
    for _ in 0..1000 {
        let x = xt + level.random.next_int_bounded(r) - level.random.next_int_bounded(r);
        let y = yt + level.random.next_int_bounded(r) - level.random.next_int_bounded(r);
        let z = zt + level.random.next_int_bounded(r) - level.random.next_int_bounded(r);
        let t = level.get_tile(x, y, z);
        if t > 0
            && let Some(block) = blocks().get(t)
        {
            block.animate_tick(level, x, y, z, &mut animate_random);
        }
    }
}

/// `handleGrabTexture`'s block: grass picks dirt, a double slab the slab, bedrock stone.
pub fn grabbed_tile(t: i32) -> i32 {
    match t {
        tile::GRASS => tile::DIRT,
        tile::STONE_SLAB => tile::STONE_SLAB_HALF,
        tile::UNBREAKABLE => tile::ROCK,
        t => t,
    }
}
