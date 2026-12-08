//! Draws one of the menus offscreen into a PNG, over the dirt background, as the game shows it before a world is
//! open. For comparing with the Java harness's pictures of the same screens (`screen open <name>`, then `screenshot`).
//!
//! ```sh
//! cargo run -p pc-client --example menu_scene -- target/compare/rust-options.png --screen options
//! cargo run -p pc-client --example menu_scene -- target/compare/rust-video.png --screen video --size 1280x720
//! ```
//!
//! The screens go by the harness's names: `title`, `selectworld`, `createworld`, `multiplayer`, `options`, `video`,
//! `controls`, and also `language` and `texturepacks`. The game folder is `--dir` (`target/menu-scene`), so its
//! `options.txt`, `saves/` and `texturepacks/` are what the screens show; a fresh folder shows the defaults, as the
//! harness's does. `--size WxH` (854x480) and `--seconds` (0.5) of frames before the picture is taken.
//!
//! With `PRIMECRAFT_REFERENCE_TEXTURES=D:/Downoloads/MinecraftMod` the screens wear the Java game's textures and font;
//! keep such pictures under `target/`, never in git.

use pc_client::ClientConfig;
use pc_client::game::Client;
use pc_client::gui::Screen;
use pc_client::gui::controls_screen::ControlsScreen;
use pc_client::gui::create_world_screen::CreateWorldScreen;
use pc_client::gui::join_multiplayer_screen::JoinMultiplayerScreen;
use pc_client::gui::language_select_screen::LanguageSelectScreen;
use pc_client::gui::options_screen::OptionsScreen;
use pc_client::gui::select_world_screen::SelectWorldScreen;
use pc_client::gui::texture_pack_select_screen::TexturePackSelectScreen;
use pc_client::gui::video_settings_screen::VideoSettingsScreen;
use pc_protocol::ServerLauncher;
use std::path::PathBuf;
use std::time::{Duration, Instant};

type Error = Box<dyn std::error::Error>;

fn main() -> Result<(), Error> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let out_path = args.first().filter(|a| !a.starts_with("--")).cloned().unwrap_or("target/compare/menu.png".into());
    let (width, height) = flag("--size")
        .and_then(|s| s.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))))
        .unwrap_or((854u32, 480u32));
    let seconds: f32 = flag("--seconds").map_or(Ok(0.5), |s| s.parse())?;
    let name = flag("--screen").unwrap_or("title".into());
    let dir = PathBuf::from(flag("--dir").unwrap_or("target/menu-scene".into()));
    std::fs::create_dir_all(&dir)?;

    let config = ClientConfig { width, height, game_dir: Some(dir), title_screen: true, ..ClientConfig::default() };
    let launcher: ServerLauncher = Box::new(|_| Err("menu_scene opens no world".into()));
    let mut client = Client::start_offscreen(&config, launcher)?;
    let screen: Option<Box<dyn Screen>> = match name.as_str() {
        "title" => None,
        "selectworld" => Some(Box::new(SelectWorldScreen::new(None))),
        "createworld" => Some(Box::new(CreateWorldScreen::new(None))),
        "multiplayer" => Some(Box::new(JoinMultiplayerScreen::new(None))),
        "options" => Some(Box::new(OptionsScreen::new(None))),
        "video" => Some(Box::new(VideoSettingsScreen::new(None))),
        "controls" => Some(Box::new(ControlsScreen::new(None))),
        "language" => Some(Box::new(LanguageSelectScreen::new(None))),
        "texturepacks" => Some(Box::new(TexturePackSelectScreen::new(None))),
        other => return Err(format!("no screen named {other}").into()),
    };
    if screen.is_some() {
        client.play.open_screen(screen);
    }
    let start = Instant::now();
    while client.is_running() && start.elapsed().as_secs_f32() < seconds {
        client.frame();
        std::thread::sleep(Duration::from_millis(5));
    }
    let image = client.read_frame().ok_or("no frame")?;
    if let Some(parent) = std::path::Path::new(&out_path).parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&out_path, pc_assets::encode_png(&image))?;
    println!("wrote {}x{} {name} to {out_path}", image.width, image.height);
    client.shutdown();
    Ok(())
}
