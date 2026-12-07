use pc_protocol::WorldSettings;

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
}

impl Default for ClientConfig {
    fn default() -> Self {
        Self {
            width: 854,
            height: 480,
            vsync: true,
            world: WorldSettings { name: "World1".into(), seed: 0, username: "Player".into(), start_time: 0 },
        }
    }
}
