//! The in-process server, as the client sees it. The client never depends on pc-server: the executable hands it a
//! [`ServerLauncher`] that starts one, so the client crate stays buildable and testable without the server.

use crate::link::ClientLink;

/// What a new or loaded world is played with.
#[derive(Clone, Debug)]
pub struct WorldSettings {
    /// The save's folder name under `saves/`.
    pub name: String,
    /// The world's name (`level.dat`'s `LevelName`), as the world list shows it; `None` takes the folder's name. b1.7.3
    /// set it each time a world was opened (`new Level(storage, levelName, seed)`): the name typed for a new world,
    /// the listed name for an old one.
    pub level_name: Option<String>,
    /// The world seed (a typed text seed becomes its `String.hashCode`, as in b1.7.3).
    pub seed: i64,
    /// Who is playing.
    pub username: String,
    /// The level's clock for a new world, in ticks; b1.7.3 starts at 0, early morning.
    pub start_time: i64,
}

/// How a running server is doing.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct ServerStatus {
    /// Ticks run since it started.
    pub ticks: u64,
    /// Milliseconds the last ticks took on average.
    pub mspt: f32,
    /// Ticks per second over the last second; 20 when it keeps up.
    pub tps: f32,
}

/// A server running in this process.
pub trait LocalServer: Send {
    fn status(&self) -> ServerStatus;
    /// Asks the server to save and stop, and waits until it has.
    fn stop(self: Box<Self>);
    /// Singleplayer: how many chunks round the camera the client draws. b1.7.3's single-player game made every
    /// chunk its renderer asked for, so the client's own server sends that far. Other servers ignore it.
    fn set_view_distance(&self, _chunks: i32) {}
}

/// Starts a server for a world and returns it with the client's end of a link to it.
pub type ServerLauncher = Box<dyn FnMut(&WorldSettings) -> Result<(Box<dyn LocalServer>, ClientLink), String> + Send>;
