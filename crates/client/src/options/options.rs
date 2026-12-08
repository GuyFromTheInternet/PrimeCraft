//! The player's settings, kept in `options.txt` in the game's folder (Java: `net.minecraft.client.Options`,
//! PrimeCraft's).
//!
//! The file is the Java game's, line for line: `name:value`, floats written by Java's `Float.toString`, key bindings
//! as GLFW key codes after a `keyCodes:glfw` line, the lines ended by the machine's line separator as Java's
//! `PrintWriter.println` ended them. A file either game wrote reads in the other and writes back the same bytes.
//! Reading keeps Java's quirks:
//! - each line is split at every `:` and empty fields at the end are dropped, so `lastServer:host:25565` keeps only
//!   the host (b1.7.3's multiplayer screen writes the port after a `_` for this reason);
//! - a line that does not parse is skipped ("Skipping bad option"), and the lines before and after it stand;
//! - a key code from before `keyCodes:glfw` is an LWJGL 2 code, from files the game wrote before it moved to LWJGL 3;
//! - most numbers are taken as they are, out of range or not; Java's screens then failed on some (see
//!   [`Options::get_message`]).
//!
//! With no game folder (an offscreen run without `--game-dir`), nothing is read or written and the defaults hold.
//!
//! What Java's `Options` did to the rest of the game when a setting changed (the sound's volumes, the textures
//! uploaded again, every section built again) is noted in [`OptionChanges`] for the client to do.

use super::key_mapping::KeyMapping;
use crate::mouse_handler::TurnOptions;
use crate::player::MovementKeys;
use pc_core::java::{float_to_string, parse_float, parse_int, round_f32};
use pc_platform::keys::{self, KEY_NONE};
use pc_world::locale::Language;
use std::path::{Path, PathBuf};

const RENDER_DISTANCE_NAMES: [&str; 4] = [
    "options.renderDistance.far",
    "options.renderDistance.normal",
    "options.renderDistance.short",
    "options.renderDistance.tiny",
];
const DIFFICULTY_NAMES: [&str; 4] =
    ["options.difficulty.peaceful", "options.difficulty.easy", "options.difficulty.normal", "options.difficulty.hard"];
const GUI_SCALE_NAMES: [&str; 4] =
    ["options.guiScale.auto", "options.guiScale.small", "options.guiScale.normal", "options.guiScale.large"];
const FRAMERATE_LIMIT_NAMES: [&str; 3] = ["performance.max", "performance.balanced", "performance.powersaver"];

/// A setting the options screens show (Java: `Options.Option`; renamed so that it does not hide Rust's `Option`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GameOption {
    Music,
    Sound,
    InvertMouse,
    Sensitivity,
    RenderDistance,
    ViewBobbing,
    Anaglyph,
    FramerateLimit,
    Difficulty,
    Graphics,
    AmbientOcclusion,
    GuiScale,
    Gamma,
    Bloom,
    Anisotropy,
    LightPollution,
    Vsync,
    ChunkFade,
}

impl GameOption {
    /// Every option, in Java's order: `values()`.
    pub const ALL: [GameOption; 18] = [
        GameOption::Music,
        GameOption::Sound,
        GameOption::InvertMouse,
        GameOption::Sensitivity,
        GameOption::RenderDistance,
        GameOption::ViewBobbing,
        GameOption::Anaglyph,
        GameOption::FramerateLimit,
        GameOption::Difficulty,
        GameOption::Graphics,
        GameOption::AmbientOcclusion,
        GameOption::GuiScale,
        GameOption::Gamma,
        GameOption::Bloom,
        GameOption::Anisotropy,
        GameOption::LightPollution,
        GameOption::Vsync,
        GameOption::ChunkFade,
    ];

    /// `getItem(id)`: the option with this id, as the screens' buttons carry it.
    pub fn get_item(id: i32) -> Option<GameOption> {
        usize::try_from(id).ok().and_then(|i| Self::ALL.get(i)).copied()
    }

    /// `getId()`: the option's place in [`GameOption::ALL`].
    pub fn get_id(self) -> i32 {
        self as i32
    }

    /// `getCaptionId()`: the language key of the option's name.
    pub fn get_caption_id(self) -> &'static str {
        match self {
            GameOption::Music => "options.music",
            GameOption::Sound => "options.sound",
            GameOption::InvertMouse => "options.invertMouse",
            GameOption::Sensitivity => "options.sensitivity",
            GameOption::RenderDistance => "options.renderDistance",
            GameOption::ViewBobbing => "options.viewBobbing",
            GameOption::Anaglyph => "options.anaglyph",
            GameOption::FramerateLimit => "options.framerateLimit",
            GameOption::Difficulty => "options.difficulty",
            GameOption::Graphics => "options.graphics",
            GameOption::AmbientOcclusion => "options.ao",
            GameOption::GuiScale => "options.guiScale",
            GameOption::Gamma => "options.gamma",
            GameOption::Bloom => "options.bloom",
            GameOption::Anisotropy => "options.maxAnisotropy",
            GameOption::LightPollution => "options.lightPollution",
            GameOption::Vsync => "options.vsync",
            GameOption::ChunkFade => "options.chunkFade",
        }
    }

    /// `isProgress()`: a slider.
    pub fn is_progress(self) -> bool {
        matches!(
            self,
            GameOption::Music
                | GameOption::Sound
                | GameOption::Sensitivity
                | GameOption::Gamma
                | GameOption::LightPollution
                | GameOption::ChunkFade
        )
    }

    /// `isBoolean()`: a button that switches on and off.
    pub fn is_boolean(self) -> bool {
        matches!(
            self,
            GameOption::InvertMouse
                | GameOption::ViewBobbing
                | GameOption::Anaglyph
                | GameOption::AmbientOcclusion
                | GameOption::Bloom
                | GameOption::Vsync
        )
    }
}

/// What a change of the options asks of the rest of the game, which Java's `Options` did itself through
/// `minecraft`. The client takes them with [`Options::take_changes`] and acts on them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OptionChanges {
    /// `soundEngine.updateOptions()`: the music or the sound volume changed.
    pub sound: bool,
    /// `textures.reloadAll()`: the anaglyph option or the texture pack changed.
    pub textures: bool,
    /// `levelRenderer.allChanged()`: the graphics or smooth lighting changed.
    pub level_renderer: bool,
    /// `textures.reloadBlockAtlas()`: the anisotropic filtering changed.
    pub block_atlas: bool,
}

/// The player's settings.
#[derive(Clone, Debug)]
pub struct Options {
    pub music: f32,
    pub sound: f32,
    pub sensitivity: f32,
    pub invert_y_mouse: bool,
    /// 0 far to 3 tiny.
    pub view_distance: i32,
    pub bob_view: bool,
    pub anaglyph3d: bool,
    /// 0 max, 1 balanced, 2 power saver.
    pub fps_limit: i32,
    pub fancy_graphics: bool,
    pub ambient_occlusion: bool,
    /// The Brightness option: 0 is the game's own light, 1 lifts the dark as far as it goes.
    pub gamma: f32,
    /// The Bloom option: bright light sources glow softly into the air.
    pub bloom: bool,
    /// The Anisotropic Filtering option: 0 off, 1 to 3 for 2x, 4x and 8x.
    pub anisotropy: i32,
    /// The Light Pollution option, 1 (the darkest sky) to 9 (a city centre), on the Bortle scale.
    pub light_pollution: i32,
    /// The VSync option.
    pub vsync: bool,
    /// The Chunk Fade option: seconds a section takes to fade in, 0 to 2 in steps of 0.05.
    pub chunk_fade: f32,
    /// The texture pack's file name, or "Default" (`TexturePackRepository`).
    pub skin: String,
    /// `keyMappings`: forward, left, back, right, jump, sneak, drop, inventory, chat, fog and effects, in Java's
    /// order (the controls screen's and the file's). [`Options::KEY_UP`] and the rest index it.
    pub key_mappings: [KeyMapping; 11],
    /// 0 peaceful to 3 hard.
    pub difficulty: i32,
    pub hide_gui: bool,
    pub third_person_view: bool,
    pub render_debug: bool,
    /// `lastMpIp`: the last server joined, its `:` written as `_`.
    pub last_mp_ip: String,
    /// The language code, one of `Language::get_languages`.
    pub language: String,
    pub is_flying: bool,
    pub smooth_camera: bool,
    pub fixed_camera: bool,
    pub fly_speed: f32,
    pub camera_speed: f32,
    /// 0 auto, then small, normal and large.
    pub gui_scale: i32,
    /// `optionsFile`: `options.txt` in the game's folder, or none.
    options_file: Option<PathBuf>,
    changes: OptionChanges,
}

impl Default for Options {
    fn default() -> Self {
        Self::new()
    }
}

impl Options {
    pub const KEY_UP: usize = 0;
    pub const KEY_LEFT: usize = 1;
    pub const KEY_DOWN: usize = 2;
    pub const KEY_RIGHT: usize = 3;
    pub const KEY_JUMP: usize = 4;
    pub const KEY_SNEAK: usize = 5;
    pub const KEY_DROP: usize = 6;
    pub const KEY_INVENTORY: usize = 7;
    pub const KEY_CHAT: usize = 8;
    pub const KEY_FOG: usize = 9;
    pub const KEY_EFFECTS: usize = 10;

    /// `new Options()`: the defaults, with no file.
    pub fn new() -> Self {
        Options {
            music: 1.0,
            sound: 1.0,
            sensitivity: 0.5,
            invert_y_mouse: false,
            view_distance: 0,
            bob_view: true,
            anaglyph3d: false,
            fps_limit: 1,
            fancy_graphics: true,
            ambient_occlusion: true,
            gamma: 0.0,
            bloom: true,
            anisotropy: 0,
            light_pollution: 1,
            vsync: true,
            chunk_fade: 0.75,
            skin: "Default".into(),
            key_mappings: [
                KeyMapping::new("key.forward", keys::KEY_A + 22),
                KeyMapping::new("key.left", keys::KEY_A),
                KeyMapping::new("key.back", keys::KEY_A + 18),
                KeyMapping::new("key.right", keys::KEY_A + 3),
                KeyMapping::new("key.jump", keys::KEY_SPACE),
                KeyMapping::new("key.sneak", keys::KEY_LEFT_SHIFT),
                KeyMapping::new("key.drop", keys::KEY_A + 16),
                KeyMapping::new("key.inventory", keys::KEY_A + 4),
                KeyMapping::new("key.chat", keys::KEY_A + 19),
                KeyMapping::new("key.fog", keys::KEY_A + 5),
                // Opens the effects screen, for trying out the weather and the light and taking any item.
                KeyMapping::new("key.effects", keys::KEY_A + 15),
            ],
            difficulty: 2,
            hide_gui: false,
            third_person_view: false,
            render_debug: false,
            last_mp_ip: String::new(),
            language: Language::DEFAULT.into(),
            is_flying: false,
            smooth_camera: false,
            fixed_camera: false,
            fly_speed: 1.0,
            camera_speed: 1.0,
            gui_scale: 0,
            options_file: None,
            changes: OptionChanges::default(),
        }
    }

    /// `new Options(minecraft, workingDirectory)`: the options of `options.txt` in the game's folder, which also
    /// switch the language. With no folder, the defaults, kept nowhere.
    pub fn open(game_dir: Option<&Path>, language: &mut Language) -> Self {
        let mut options = Self::new();
        options.options_file = game_dir.map(|dir| dir.join("options.txt"));
        options.load(language);
        options
    }

    /// The file the options are kept in, if any.
    pub fn options_file(&self) -> Option<&Path> {
        self.options_file.as_deref()
    }

    /// The binding at `i` of [`Options::key_mappings`].
    pub fn key(&self, i: usize) -> i32 {
        self.key_mappings[i].key
    }

    /// The six movement keys, as the keyboard input reads them.
    pub fn movement_keys(&self) -> MovementKeys {
        MovementKeys {
            up: self.key(Self::KEY_UP),
            down: self.key(Self::KEY_DOWN),
            left: self.key(Self::KEY_LEFT),
            right: self.key(Self::KEY_RIGHT),
            jump: self.key(Self::KEY_JUMP),
            sneak: self.key(Self::KEY_SNEAK),
        }
    }

    /// What the mouse's turning reads.
    pub fn turn_options(&self) -> TurnOptions {
        TurnOptions {
            sensitivity: self.sensitivity,
            invert_y_mouse: self.invert_y_mouse,
            smooth_camera: self.smooth_camera,
        }
    }

    /// `textures.reloadAll()` from a screen: the texture pack changed. The client reads the textures again, from the
    /// selected pack first.
    pub fn request_texture_reload(&mut self) {
        self.changes.textures = true;
    }

    /// What the changes since the last call ask of the game; cleared.
    pub fn take_changes(&mut self) -> OptionChanges {
        std::mem::take(&mut self.changes)
    }

    /// `getKeyDescription(i)`: the action of binding `i`, in the current language.
    pub fn get_key_description(&self, i: usize, language: &Language) -> String {
        language.get_element(self.key_mappings[i].name).to_string()
    }

    /// `getKeyMessage(i)`: the name of binding `i`'s key. Keys are named in English capitals ("LSHIFT"); a language
    /// may give a key its own name as `key.lwjgl.<NAME>`.
    pub fn get_key_message(&self, i: usize, language: &Language) -> String {
        let name = keys::key_name(self.key_mappings[i].key);
        let key = format!("key.lwjgl.{name}");
        if language.has(&key) { language.get_element(&key).to_string() } else { name }
    }

    /// `setKey(i, key)`: binds `key` to action `i`, and saves.
    pub fn set_key(&mut self, i: usize, key: i32) {
        self.key_mappings[i].key = key;
        self.save();
    }

    /// `set(item, value)`: a slider moved to `value` (0 to 1). Not saved until the screen is left, as in Java.
    pub fn set(&mut self, item: GameOption, value: f32) {
        match item {
            GameOption::Music => {
                self.music = value;
                self.changes.sound = true;
            }
            GameOption::Sound => {
                self.sound = value;
                self.changes.sound = true;
            }
            GameOption::Sensitivity => self.sensitivity = value,
            GameOption::Gamma => self.gamma = value,
            GameOption::LightPollution => {
                self.light_pollution = 1 + round_f32(java_max(0.0, java_min(value, 1.0)) * 8.0);
            }
            GameOption::ChunkFade => {
                self.chunk_fade = round_f32(java_max(0.0, java_min(value, 1.0)) * 40.0) as f32 / 20.0;
            }
            _ => {}
        }
    }

    /// `toggle(option, dir)`: a button pressed, one step forward (or back with `dir` -1); saves.
    pub fn toggle(&mut self, option: GameOption, dir: i32) {
        match option {
            GameOption::InvertMouse => self.invert_y_mouse = !self.invert_y_mouse,
            GameOption::RenderDistance => self.view_distance = self.view_distance.wrapping_add(dir) & 3,
            GameOption::GuiScale => self.gui_scale = self.gui_scale.wrapping_add(dir) & 3,
            GameOption::ViewBobbing => self.bob_view = !self.bob_view,
            GameOption::Anaglyph => {
                self.anaglyph3d = !self.anaglyph3d;
                self.changes.textures = true;
            }
            GameOption::FramerateLimit => self.fps_limit = self.fps_limit.wrapping_add(dir).wrapping_add(3) % 3,
            GameOption::Difficulty => self.difficulty = self.difficulty.wrapping_add(dir) & 3,
            GameOption::Graphics => {
                self.fancy_graphics = !self.fancy_graphics;
                self.changes.level_renderer = true;
            }
            GameOption::AmbientOcclusion => {
                self.ambient_occlusion = !self.ambient_occlusion;
                self.changes.level_renderer = true;
            }
            GameOption::Bloom => self.bloom = !self.bloom,
            GameOption::Anisotropy => {
                self.anisotropy = self.anisotropy.wrapping_add(dir).wrapping_add(4) % 4;
                self.changes.block_atlas = true;
            }
            GameOption::Vsync => self.vsync = !self.vsync,
            _ => {}
        }
        self.save();
    }

    /// `getProgressValue(item)`: where a slider stands, 0 to 1.
    pub fn get_progress_value(&self, item: GameOption) -> f32 {
        match item {
            GameOption::Music => self.music,
            GameOption::Sound => self.sound,
            GameOption::Sensitivity => self.sensitivity,
            GameOption::LightPollution => (self.light_pollution - 1) as f32 / 8.0,
            GameOption::ChunkFade => self.chunk_fade / 2.0,
            GameOption::Gamma => self.gamma,
            _ => 0.0,
        }
    }

    /// `getBooleanValue(item)`.
    pub fn get_boolean_value(&self, item: GameOption) -> bool {
        match item {
            GameOption::InvertMouse => self.invert_y_mouse,
            GameOption::ViewBobbing => self.bob_view,
            GameOption::Anaglyph => self.anaglyph3d,
            GameOption::Bloom => self.bloom,
            GameOption::AmbientOcclusion => self.ambient_occlusion,
            GameOption::Vsync => self.vsync,
            _ => false,
        }
    }

    /// `getMessage(item)`: the text on the option's button, in the current language.
    ///
    /// A render distance, difficulty, GUI scale or performance that the file set out of range made Java's screens
    /// throw (`ArrayIndexOutOfBoundsException`); here the button shows the caption alone.
    pub fn get_message(&self, item: GameOption, language: &Language) -> String {
        let caption = format!("{}: ", language.get_element(item.get_caption_id()));
        let element = |key: &str| language.get_element(key).to_string();
        let named = |names: &[&str], i: i32| {
            usize::try_from(i).ok().and_then(|i| names.get(i)).map_or(String::new(), |key| element(key))
        };
        if item.is_progress() {
            let value = self.get_progress_value(item);
            match item {
                GameOption::Sensitivity => {
                    if value == 0.0 {
                        caption + &element("options.sensitivity.min")
                    } else if value == 1.0 {
                        caption + &element("options.sensitivity.max")
                    } else {
                        format!("{caption}{}%", (value * 200.0) as i32)
                    }
                }
                GameOption::LightPollution => {
                    caption + &element(&format!("options.lightPollution.{}", self.light_pollution))
                }
                // Worded whole, as Minecraft 26.1 words it.
                GameOption::ChunkFade => {
                    if self.chunk_fade <= 0.0 {
                        element("options.chunkFade.none")
                    } else {
                        let seconds = format_fixed(f64::from(self.chunk_fade), 2);
                        language.get_element_with("options.chunkFade.seconds", &[&seconds])
                    }
                }
                GameOption::Gamma => {
                    if value == 0.0 {
                        caption + &element("options.gamma.min")
                    } else if value == 1.0 {
                        caption + &element("options.gamma.max")
                    } else {
                        format!("{caption}+{}%", (value * 100.0) as i32)
                    }
                }
                _ => {
                    if value == 0.0 {
                        caption + &element("options.off")
                    } else {
                        format!("{caption}{}%", (value * 100.0) as i32)
                    }
                }
            }
        } else if item.is_boolean() {
            caption + &element(if self.get_boolean_value(item) { "options.on" } else { "options.off" })
        } else {
            match item {
                GameOption::RenderDistance => caption + &named(&RENDER_DISTANCE_NAMES, self.view_distance),
                GameOption::Difficulty => caption + &named(&DIFFICULTY_NAMES, self.difficulty),
                GameOption::GuiScale => caption + &named(&GUI_SCALE_NAMES, self.gui_scale),
                GameOption::FramerateLimit => caption + &named(&FRAMERATE_LIMIT_NAMES, self.fps_limit),
                GameOption::Graphics => {
                    caption
                        + &element(if self.fancy_graphics { "options.graphics.fancy" } else { "options.graphics.fast" })
                }
                GameOption::Anisotropy => {
                    if self.anisotropy == 0 {
                        caption + &element("options.off")
                    } else {
                        let times = (1i32.wrapping_shl(self.anisotropy as u32)).to_string();
                        caption + &language.get_element_with("options.multiplier", &[&times])
                    }
                }
                _ => caption,
            }
        }
    }

    /// `load()`: reads `options.txt` if there is one, then switches the language to its `lang` (an unknown one is
    /// English). With no file the language is left alone.
    pub fn load(&mut self, language: &mut Language) {
        let Some(file) = &self.options_file else { return };
        let bytes = match std::fs::read(file) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
            Err(e) => {
                tracing::warn!("Failed to load options: {e}");
                return;
            }
        };
        // `FileReader`: the machine's charset, UTF-8 since JDK 18; bad bytes become U+FFFD as Java's decoder makes them.
        let text = pc_core::java::decode_utf8(&bytes);
        for line in self.load_text(&text) {
            tracing::info!("Skipping bad option: {line}");
        }
        language.set_language(&self.language);
        self.language = language.get_language().to_string();
    }

    /// The reading half of `load()`: each line of `text` taken as Java takes it. Returns the lines Java skipped
    /// ("Skipping bad option").
    pub fn load_text(&mut self, text: &str) -> Vec<String> {
        let mut skipped = Vec::new();
        // Files from before LWJGL 3 hold LWJGL 2 key codes; "keyCodes:glfw" comes before the keys in newer ones.
        let mut glfw_key_codes = false;
        for line in java_lines(text) {
            if self.load_line(line, &mut glfw_key_codes).is_none() {
                skipped.push(line.to_string());
            }
        }
        skipped
    }

    /// One line of `load()`. `None` where Java threw and skipped the rest of the line.
    fn load_line(&mut self, s: &str, glfw_key_codes: &mut bool) -> Option<()> {
        let parts = java_split(s);
        let name = *parts.first()?;
        let value = || parts.get(1).copied();
        let flag = || value().map(|v| v == "true");
        match name {
            "music" => self.music = read_float(value()?)?,
            "sound" => self.sound = read_float(value()?)?,
            "mouseSensitivity" => self.sensitivity = read_float(value()?)?,
            "invertYMouse" => self.invert_y_mouse = flag()?,
            "viewDistance" => self.view_distance = parse_int(value()?)?,
            "guiScale" => self.gui_scale = parse_int(value()?)?,
            "bobView" => self.bob_view = flag()?,
            "anaglyph3d" => self.anaglyph3d = flag()?,
            "fpsLimit" => self.fps_limit = parse_int(value()?)?,
            "difficulty" => self.difficulty = parse_int(value()?)?,
            "fancyGraphics" => self.fancy_graphics = flag()?,
            "ao" => self.ambient_occlusion = flag()?,
            "gamma" => self.gamma = java_max(0.0, java_min(read_float(value()?)?, 1.0)),
            "bloom" => self.bloom = flag()?,
            "anisotropy" => self.anisotropy = parse_int(value()?)?.clamp(0, 3),
            "lightPollution" => self.light_pollution = parse_int(value()?)?.clamp(1, 9),
            "enableVsync" => self.vsync = flag()?,
            "chunkFade" => {
                let v = java_max(0.0, java_min(read_float(value()?)?, 2.0));
                self.chunk_fade = round_f32(v * 20.0) as f32 / 20.0;
            }
            "skin" => self.skin = value()?.to_string(),
            "lastServer" => {
                if let Some(v) = value() {
                    self.last_mp_ip = v.to_string();
                }
            }
            "lang" => self.language = value()?.to_string(),
            "keyCodes" => *glfw_key_codes = value()? == "glfw",
            _ => {
                for mapping in &mut self.key_mappings {
                    if name.strip_prefix("key_") == Some(mapping.name) {
                        let mut key = parse_int(value()?)?;
                        if !*glfw_key_codes {
                            key = keys::from_lwjgl2(key);
                        }
                        if key != KEY_NONE {
                            mapping.key = key;
                        }
                    }
                }
            }
        }
        Some(())
    }

    /// The text `save()` writes, each line ended by `line_separator` (`PrintWriter.println`).
    pub fn to_text(&self, line_separator: &str) -> String {
        let b = |v: bool| if v { "true" } else { "false" };
        let mut lines = vec![
            format!("music:{}", float_to_string(self.music)),
            format!("sound:{}", float_to_string(self.sound)),
            format!("invertYMouse:{}", b(self.invert_y_mouse)),
            format!("mouseSensitivity:{}", float_to_string(self.sensitivity)),
            format!("viewDistance:{}", self.view_distance),
            format!("guiScale:{}", self.gui_scale),
            format!("bobView:{}", b(self.bob_view)),
            format!("anaglyph3d:{}", b(self.anaglyph3d)),
            format!("fpsLimit:{}", self.fps_limit),
            format!("difficulty:{}", self.difficulty),
            format!("fancyGraphics:{}", b(self.fancy_graphics)),
            format!("ao:{}", b(self.ambient_occlusion)),
            format!("gamma:{}", float_to_string(self.gamma)),
            format!("bloom:{}", b(self.bloom)),
            format!("anisotropy:{}", self.anisotropy),
            format!("lightPollution:{}", self.light_pollution),
            format!("enableVsync:{}", b(self.vsync)),
            format!("chunkFade:{}", float_to_string(self.chunk_fade)),
            format!("skin:{}", self.skin),
            format!("lastServer:{}", self.last_mp_ip),
            format!("lang:{}", self.language),
            "keyCodes:glfw".to_string(),
        ];
        for mapping in &self.key_mappings {
            lines.push(format!("key_{}:{}", mapping.name, mapping.key));
        }
        let mut text = String::new();
        for line in lines {
            text.push_str(&line);
            text.push_str(line_separator);
        }
        text
    }

    /// `save()`: writes `options.txt`, if the options have a file.
    pub fn save(&self) {
        let Some(file) = &self.options_file else { return };
        if let Err(e) = std::fs::write(file, self.to_text(LINE_SEPARATOR)) {
            tracing::warn!("Failed to save options: {e}");
        }
    }
}

/// `System.lineSeparator()`, which Java's `println` ends each line with.
pub const LINE_SEPARATOR: &str = if cfg!(windows) { "\r\n" } else { "\n" };

/// `readFloat`: "true" is 1, "false" is 0, anything else `Float.parseFloat`.
fn read_float(value: &str) -> Option<f32> {
    match value {
        "true" => Some(1.0),
        "false" => Some(0.0),
        _ => parse_float(value),
    }
}

/// `Math.max(float, float)`: NaN wins, and 0.0 is greater than -0.0.
fn java_max(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() {
        f32::NAN
    } else if a == 0.0 && b == 0.0 {
        if a.is_sign_negative() { b } else { a }
    } else if a >= b {
        a
    } else {
        b
    }
}

/// `Math.min(float, float)`: NaN wins, and -0.0 is less than 0.0.
fn java_min(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() {
        f32::NAN
    } else if a == 0.0 && b == 0.0 {
        if a.is_sign_negative() { a } else { b }
    } else if a <= b {
        a
    } else {
        b
    }
}

/// `BufferedReader.readLine` over the whole text: lines end at `\n`, `\r` or `\r\n`, and a last line without an end
/// counts.
fn java_lines(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let bytes = text.as_bytes();
    let (mut start, mut i) = (0, 0);
    while i < bytes.len() {
        match bytes[i] {
            b'\n' => {
                lines.push(&text[start..i]);
                start = i + 1;
            }
            b'\r' => {
                lines.push(&text[start..i]);
                if bytes.get(i + 1) == Some(&b'\n') {
                    i += 1;
                }
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    if start < bytes.len() {
        lines.push(&text[start..]);
    }
    lines
}

/// `s.split(":")`: the fields between the colons, with the empty ones at the end dropped (all of them, for a line of
/// colons). A line without a colon is one field, even when empty.
fn java_split(s: &str) -> Vec<&str> {
    if !s.contains(':') {
        return vec![s];
    }
    let mut parts: Vec<&str> = s.split(':').collect();
    while parts.last() == Some(&"") {
        parts.pop();
    }
    parts
}

/// `String.format(Locale.ROOT, "%.<decimals>f", v)`: Java rounds the double's shortest decimal digits half up.
pub fn format_fixed(v: f64, decimals: usize) -> String {
    let text = pc_core::java::double_to_string(v.abs());
    // The digits and the power of ten of the first one.
    let (mantissa, exponent) = match text.split_once('E') {
        Some((m, e)) => (m, e.parse::<i32>().unwrap_or(0)),
        None => (text.as_str(), 0),
    };
    let (int_part, frac_part) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let mut digits: Vec<u8> = int_part.bytes().chain(frac_part.bytes()).map(|c| c - b'0').collect();
    // The place of the decimal point within `digits`.
    let mut point = int_part.len() as i32 + exponent;
    while point <= 0 {
        digits.insert(0, 0);
        point += 1;
    }
    let keep = point as usize + decimals;
    if digits.len() > keep {
        let up = digits[keep] >= 5;
        digits.truncate(keep);
        if up {
            let mut i = keep;
            loop {
                if i == 0 {
                    digits.insert(0, 1);
                    point += 1;
                    break;
                }
                i -= 1;
                if digits[i] == 9 {
                    digits[i] = 0;
                } else {
                    digits[i] += 1;
                    break;
                }
            }
        }
    }
    while digits.len() < point as usize + decimals {
        digits.push(0);
    }
    let point = point as usize;
    let mut out = String::new();
    if v.is_sign_negative() && digits.iter().any(|&d| d != 0) {
        out.push('-');
    }
    let int_digits = &digits[..point];
    let first_nonzero = int_digits.iter().position(|&d| d != 0).unwrap_or(int_digits.len().saturating_sub(1));
    out.extend(int_digits[first_nonzero..].iter().map(|d| char::from(b'0' + d)));
    if decimals > 0 {
        out.push('.');
        out.extend(digits[point..point + decimals].iter().map(|d| char::from(b'0' + d)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_like_java() {
        assert_eq!(java_split("a:b"), ["a", "b"]);
        assert_eq!(java_split("lastServer:"), ["lastServer"]);
        assert_eq!(java_split("lastServer:host:25565"), ["lastServer", "host", "25565"]);
        assert_eq!(java_split(":a"), ["", "a"]);
        assert_eq!(java_split("::"), Vec::<&str>::new());
        assert_eq!(java_split(""), [""]);
    }

    #[test]
    fn lines_like_java() {
        assert_eq!(java_lines("a\r\nb\rc\n\nd"), ["a", "b", "c", "", "d"]);
        assert_eq!(java_lines("a\n"), ["a"]);
        assert!(java_lines("").is_empty());
    }

    #[test]
    fn fixed_like_java() {
        assert_eq!(format_fixed(f64::from(0.75f32), 2), "0.75");
        assert_eq!(format_fixed(f64::from(0.05f32), 2), "0.05");
        assert_eq!(format_fixed(f64::from(2.0f32), 2), "2.00");
        assert_eq!(format_fixed(0.125, 2), "0.13");
        assert_eq!(format_fixed(0.995, 2), "1.00");
        assert_eq!(format_fixed(1.0e-4, 2), "0.00");
        assert_eq!(format_fixed(123.456, 1), "123.5");
    }

    #[test]
    fn old_key_codes_before_glfw() {
        let mut o = Options::new();
        let skipped = o.load_text("key_key.forward:17\nkeyCodes:glfw\nkey_key.left:65\nkey_key.back:x\nbogus\n");
        assert_eq!(o.key(Options::KEY_UP), keys::KEY_A + 22);
        assert_eq!(o.key(Options::KEY_LEFT), keys::KEY_A);
        assert_eq!(skipped, ["key_key.back:x"]);
    }
}
