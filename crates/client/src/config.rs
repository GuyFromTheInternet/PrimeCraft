use pc_protocol::WorldSettings;
use std::path::PathBuf;

/// How the client starts: the window, and what it opens: the title screen, a world, or a server. (b1.7.3 read these
/// from its command line; the player's settings are in `options.txt`, [`crate::options::Options`].)
#[derive(Clone, Debug)]
pub struct ClientConfig {
    /// The drawable size in pixels: b1.7.3's 854 x 480 by default.
    pub width: u32,
    pub height: u32,
    pub vsync: bool,
    /// The world to open at start, unless `title_screen` or `connect` say otherwise.
    pub world: WorldSettings,
    /// A server to join instead, as `host` or `host:port` (b1.7.3's multiplayer screen; the port defaults to 25565).
    /// The player's name is `world.username`; the rest of `world` is the server's.
    pub connect: Option<String>,
    /// The game's folder ([`crate::game_dir`]): the options, the stats, the worlds, the texture packs and the
    /// screenshots. `None` keeps no files, as in tests.
    pub game_dir: Option<PathBuf>,
    /// Start at the title screen instead of opening `world` (`connect` still joins its server, from the connect
    /// screen). The game's command line sets it unless a world, a seed or a server is named.
    pub title_screen: bool,
    /// The time of day an offscreen picture's sky is held at, as the Java harness's `time set` held it; `None` shows
    /// the world's own clock. The command line's `--time` sets it.
    pub hold_day_time: Option<i64>,
    /// Starts the resource download thread (`pc_audio::BackgroundDownloader`), which fetches the sounds the sound
    /// folder lacks. The game's window turns it on; tests, offscreen runs and the harness leave it off, as the Java
    /// harness never started it.
    pub download_resources: bool,
}

impl Default for ClientConfig {
    fn default() -> Self {
        Self {
            width: 854,
            height: 480,
            vsync: true,
            world: WorldSettings {
                name: "World1".into(),
                level_name: None,
                seed: 0,
                username: "Player".into(),
                start_time: 0,
            },
            connect: None,
            game_dir: None,
            title_screen: false,
            hold_day_time: None,
            download_resources: false,
        }
    }
}
