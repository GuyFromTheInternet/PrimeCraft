//! The menus against the Java game: the GUI size at a spread of window sizes and GUI scales, and every widget each
//! WP19b screen's init makes (buttons with their id, place, size, state, kind and text; text boxes; lists) at every
//! one of those GUI sizes, in English, and once more in Russian. Also the characters `SharedConstants` read from the
//! game's files.
//!
//! Regenerate the data with (see tools/java-ref/MenuRef.java):
//!
//! ```sh
//! JAVA="C:/Program Files/Java/jdk-25/bin/java.exe"
//! L=D:/Downoloads/MinecraftMod/libraries/org/lwjgl
//! CP="D:/Downoloads/MinecraftMod/minecraft/bin;D:/Downoloads/MinecraftMod/minecraft/jars/deobfuscated.jar;$L/lwjgl/3.4.3/lwjgl-3.4.3.jar;$L/lwjgl-glfw/3.4.3/lwjgl-glfw-3.4.3.jar"
//! "$JAVA" -Duser.language=en -Duser.country=US -cp "$CP" tools/java-ref/MenuRef.java target/menuref | gzip -9n > crates/client/tests/data/menu_layout.txt.gz
//! ```

use pc_assets::Assets;
use pc_assets::texture_pack::TexturePackRepository;
use pc_client::game::play::Play;
use pc_client::gui::button::ButtonKind;
use pc_client::gui::confirm_screen::ConfirmScreen;
use pc_client::gui::connect_screen::ConnectScreen;
use pc_client::gui::controls_screen::ControlsScreen;
use pc_client::gui::create_world_screen::CreateWorldScreen;
use pc_client::gui::disconnected_screen::DisconnectedScreen;
use pc_client::gui::error_screen::ErrorScreen;
use pc_client::gui::join_multiplayer_screen::JoinMultiplayerScreen;
use pc_client::gui::language_select_screen::LanguageSelectScreen;
use pc_client::gui::level_conflict_screen::LevelConflictScreen;
use pc_client::gui::options_screen::OptionsScreen;
use pc_client::gui::out_of_memory_screen::OutOfMemoryScreen;
use pc_client::gui::rename_world_screen::RenameWorldScreen;
use pc_client::gui::screen::{Screen, init_screen};
use pc_client::gui::screen_size_calculator::ScreenSizeCalculator;
use pc_client::gui::scrolled_selection_list::ScrolledSelectionList;
use pc_client::gui::select_world_screen::SelectWorldScreen;
use pc_client::gui::text_box::TextBox;
use pc_client::gui::texture_pack_select_screen::TexturePackSelectScreen;
use pc_client::gui::title_screen::TitleScreen;
use pc_client::gui::video_settings_screen::VideoSettingsScreen;
use pc_client::user::User;
use pc_core::java::float_to_string;
use pc_nbt::CompoundTag;
use pc_storage::mc_region_level_storage_source::McRegionLevelStorageSource;
use pc_world::shared_constants;
use std::io::Read;
use std::path::{Path, PathBuf};

fn data() -> String {
    let path = format!("{}/tests/data/menu_layout.txt.gz", env!("CARGO_MANIFEST_DIR"));
    let file = std::fs::File::open(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut text = String::new();
    flate2::read::GzDecoder::new(file).read_to_string(&mut text).unwrap();
    text
}

/// A line as MenuRef printed it: the fields joined by tabs, with `\`, tab, newline and return escaped.
fn line(fields: &[String]) -> String {
    let escape = |s: &String| s.replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n").replace('\r', "\\r");
    fields.iter().map(escape).collect::<Vec<_>>().join("\t")
}

macro_rules! fields {
    ($($f:expr),* $(,)?) => { [$($f.to_string()),*] };
}

fn utf16_hex(s: &str) -> String {
    s.encode_utf16().map(|u| format!("{u:x}")).collect::<Vec<_>>().join(" ")
}

/// A scratch game folder: `saves/World1`, named "My World", and an empty `texturepacks/`.
fn game_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pc_menu_layout_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let world = dir.join("saves").join("World1");
    std::fs::create_dir_all(&world).unwrap();
    let mut data = CompoundTag::new();
    data.put_string("LevelName", "My World");
    let mut root = CompoundTag::new();
    root.put_compound("Data", data);
    std::fs::write(world.join("level.dat"), pc_nbt::write_compressed("", &root).unwrap()).unwrap();
    dir
}

fn play(dir: &Path) -> Play {
    let mut play = Play::new(User::new("tester"), true);
    play.game_dir = Some(dir.to_path_buf());
    play.level_source = Some(McRegionLevelStorageSource::new(dir.join("saves")));
    play.skins = Some(TexturePackRepository::new(Some(dir), &play.options.skin, &Assets::at(dir.join("no-assets"))));
    play
}

/// What init made: the screen's line, its buttons, then its text boxes and its list.
fn widgets(name: &str, lang: &str, w: i32, h: i32, screen: &mut dyn Screen, play: &mut Play) -> Vec<String> {
    init_screen(screen, play, w, h);
    let mut out = vec![line(&fields!["screen", name, lang, w, h])];
    for b in &screen.base().buttons {
        let kind = match b.kind {
            ButtonKind::Plain => "plain".to_string(),
            ButtonKind::Small { option: None } => "small -".to_string(),
            ButtonKind::Small { option: Some(o) } => format!("small {o}"),
            ButtonKind::Slide { option, value, .. } => format!("slide {option} {}", float_to_string(value)),
        };
        out.push(line(&fields!["button", b.id, b.x, b.y, b.w, b.h, b.active, b.visible, kind, b.msg]));
    }
    for t in text_boxes(screen) {
        out.push(line(&fields!["box", t.x, t.y, t.w, t.h, t.focused, t.max_length, t.text]));
    }
    if let Some(l) = list(screen) {
        let (x0, y0, x1, y1) = l.bounds();
        out.push(line(&fields!["list", x0, y0, x1, y1, l.item_height]));
    }
    out
}

struct TextBoxView {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    focused: bool,
    max_length: usize,
    text: String,
}

fn view(t: &TextBox) -> TextBoxView {
    let (x, y, w, h) = t.bounds();
    TextBoxView { x, y, w, h, focused: t.focused, max_length: t.max_length(), text: t.get_text().to_string() }
}

/// The screen's text boxes, for the screens that have them.
fn text_boxes(s: &dyn Screen) -> Vec<TextBoxView> {
    let any = s.as_any();
    if let Some(s) = any.downcast_ref::<CreateWorldScreen>() {
        s.text_boxes().into_iter().map(view).collect()
    } else if let Some(s) = any.downcast_ref::<RenameWorldScreen>() {
        s.text_boxes().into_iter().map(view).collect()
    } else if let Some(s) = any.downcast_ref::<JoinMultiplayerScreen>() {
        s.text_boxes().into_iter().map(view).collect()
    } else {
        Vec::new()
    }
}

/// The screen's list, for the screens that have one.
fn list(s: &dyn Screen) -> Option<&ScrolledSelectionList> {
    let any = s.as_any();
    if let Some(s) = any.downcast_ref::<SelectWorldScreen>() {
        Some(s.list())
    } else {
        any.downcast_ref::<TexturePackSelectScreen>().map(|s| s.list())
    }
}

/// Every screen MenuRef inits, in its order, at one GUI size.
fn screens(play: &mut Play, lang: &str, w: i32, h: i32) -> Vec<String> {
    let mut out = Vec::new();
    let mut add = |name: &str, play: &mut Play, mut screen: Box<dyn Screen>| {
        out.extend(widgets(name, lang, w, h, screen.as_mut(), play));
    };
    add("title", play, Box::new(TitleScreen::new(&[])));
    add("select_world", play, Box::new(SelectWorldScreen::new(None)));
    add("create_world", play, Box::new(CreateWorldScreen::new(None)));
    add("rename_world", play, Box::new(RenameWorldScreen::new(None, "World1".into())));
    let parent: Box<dyn Screen> = Box::<LevelConflictScreen>::default();
    let confirm = ConfirmScreen::new(
        parent,
        "Question one".into(),
        "Question two".into(),
        "Yes please".into(),
        "No thanks".into(),
        7,
    );
    add("confirm", play, Box::new(confirm));
    add("level_conflict", play, Box::<LevelConflictScreen>::default());
    // Nothing listens on port 1: the screen's thread fails at once, and the test never ticks the screen to hear it.
    let connect = ConnectScreen::new(play, "127.0.0.1", 1);
    add("connect", play, Box::new(connect));
    play.options.last_mp_ip = String::new();
    add("join_multiplayer", play, Box::new(JoinMultiplayerScreen::new(None)));
    play.options.last_mp_ip = "example.org_25565".into();
    add("join_multiplayer_ip", play, Box::new(JoinMultiplayerScreen::new(None)));
    play.options.last_mp_ip = String::new();
    let disconnected =
        DisconnectedScreen::new("connect.failed", "disconnect.genericReason".into(), "Connection refused".into());
    add("disconnected", play, Box::new(disconnected));
    add("error", play, Box::new(ErrorScreen::new("Title", "Message")));
    add("out_of_memory", play, Box::<OutOfMemoryScreen>::default());
    add("options", play, Box::new(OptionsScreen::new(None)));
    add("video_settings", play, Box::new(VideoSettingsScreen::new(None)));
    add("controls", play, Box::new(ControlsScreen::new(None)));
    add("language_select", play, Box::new(LanguageSelectScreen::new(None)));
    add("texture_pack_select", play, Box::new(TexturePackSelectScreen::new(None)));
    out
}

#[test]
fn menus_match_java() {
    let text = data();
    let java: Vec<&str> = text.lines().collect();
    let dir = game_dir();
    let mut play = play(&dir);

    let mut rust = vec![
        line(&fields!["letters", "fontLetters", utf16_hex(shared_constants::FONT_LETTERS)]),
        line(&fields!["letters", "extraLetters", utf16_hex(shared_constants::EXTRA_LETTERS)]),
        line(&fields![
            "letters",
            "illegal",
            utf16_hex(&shared_constants::ILLEGAL_FILE_CHARACTERS.iter().collect::<String>())
        ]),
    ];

    // The GUI sizes, in Java's order, and each one's screens once.
    let mut sizes = Vec::new();
    for l in &java {
        let f: Vec<&str> = l.split('\t').collect();
        if f[0] == "size" {
            let n: Vec<i32> = f[1..4].iter().map(|v| v.parse().unwrap()).collect();
            let ssc = ScreenSizeCalculator::new(n[2], n[0], n[1]);
            let (w, h) = (ssc.get_width(), ssc.get_height());
            rust.push(line(&fields!["size", n[0], n[1], n[2], w, h]));
            if !sizes.contains(&(w, h)) {
                sizes.push((w, h));
            }
        }
    }
    for &(w, h) in &sizes {
        rust.extend(screens(&mut play, "en_US", w, h));
    }
    play.i18n.language.set_language("ru_RU");
    rust.extend(screens(&mut play, "ru_RU", 427, 240));
    play.i18n.language.set_language("en_US");
    let _ = std::fs::remove_dir_all(&dir);

    // Line by line, counting what matched by kind.
    let mut counts = std::collections::BTreeMap::<&str, (usize, usize)>::new();
    let mut diffs = Vec::new();
    let mut differing = 0;
    for i in 0..java.len().max(rust.len()) {
        let j = java.get(i).copied().unwrap_or("<none>");
        let r = rust.get(i).map(String::as_str).unwrap_or("<none>");
        let kind = j.split('\t').next().unwrap_or("");
        let entry = counts.entry(kind).or_default();
        entry.1 += 1;
        if j == r {
            entry.0 += 1;
        } else {
            differing += 1;
            if diffs.len() < 20 {
                diffs.push(format!("line {}:\n  java {j}\n  rust {r}", i + 1));
            }
        }
    }
    let screens_compared = java.iter().filter(|l| l.starts_with("screen\t")).count();
    eprintln!("{screens_compared} screens at {} GUI sizes; matched (of compared): {counts:?}", sizes.len());
    assert_eq!(differing, 0, "lines differ from Java (the first 20):\n{}", diffs.join("\n"));
}
