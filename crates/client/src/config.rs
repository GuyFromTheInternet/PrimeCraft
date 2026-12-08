use pc_protocol::WorldSettings;
use std::path::PathBuf;

/// How the client starts: the window, and the world it opens. (b1.7.3 read these from its command line and
/// `options.txt`; the options port takes over the settings part.)
#[derive(Clone, Debug)]
pub struct ClientConfig {
    /// The drawable size in pixels: b1.7.3's 854 x 480 by default.
    pub width: u32,
    pub height: u32,
    pub vsync: bool,
    /// The world to open at start, until the title screen and world list are ported.
    pub world: WorldSettings,
    /// A server to join instead, as `host` or `host:port` (b1.7.3's multiplayer screen; the port defaults to 25565).
    /// The player's name is `world.username`; the rest of `world` is the server's.
    pub connect: Option<String>,
    /// The game's folder ([`crate::game_dir`]), where the stats are kept. `None` keeps no files, as in tests.
    pub game_dir: Option<PathBuf>,
}

impl Default for ClientConfig {
    fn default() -> Self {
        Self {
            width: 854,
            height: 480,
            vsync: true,
            world: WorldSettings { name: "World1".into(), seed: 0, username: "Player".into(), start_time: 0 },
            connect: None,
            game_dir: None,
        }
    }
}
