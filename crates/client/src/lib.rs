//! `pc-client`: the game as the player runs it (Java: `net.minecraft.client`, outside the renderer and the window).
//!
//! It owns the frame loop, input, screens, the client's copy of the level and the local player, and talks to a server
//! only through a pc-protocol link, also in singleplayer. It never depends on pc-server: the executable passes in a
//! [`pc_protocol::ServerLauncher`].

pub mod app;
pub mod config;
pub mod connection;
pub mod crash_report;
pub mod game;
pub mod game_dir;
pub mod gamemode;
pub mod gui;
pub mod level;
pub mod mouse_handler;
pub mod options;
pub mod particle;
pub mod player;
pub mod screenshot;
pub mod stats;
pub mod timer;
pub mod user;
pub mod weather;

pub use app::{run_offscreen, run_windowed};
pub use config::ClientConfig;
pub use game::{Client, ClientError};
pub use timer::Timer;
