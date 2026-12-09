//! What the singleplayer tests share: the integrated server and the client's play half (no window, no GPU), joined over
//! the in-memory link as the game joins them.
//!
//! Both run in real time, the server on its own thread at 20 ticks a second and the client stepped every 50 ms, so the
//! server's checks on digging time and distance see what they would in play. Waits are counted in the server's
//! ticks, so a busy machine, whose server ticks late, gets the time it needs. A long limit on the clock still ends a
//! wait whose server has stopped ticking.

#![allow(dead_code)]

use pc_client::game::play::{NoFrame, Play};
use pc_client::gamemode::{Ctx, MultiPlayerGameMode};
use pc_client::user::User;
use pc_core::phys::{HitResult, Vec3};
use pc_protocol::{LocalServer, PROTOCOL_VERSION, ServerboundPacket, WorldSettings};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const SEED: i64 = 42;

/// A folder of its own under the build's temporary folder, empty.
pub fn world_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pc-singleplayer-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// One session: the integrated server on `dir` and the client joined to it.
pub struct Session {
    pub server: Option<Box<dyn LocalServer>>,
    pub play: Play,
}

impl Session {
    pub fn start(dir: &Path) -> Session {
        let settings =
            WorldSettings { name: "sp".into(), level_name: None, seed: SEED, username: "Tester".into(), start_time: 0 };
        let (server, link) = pc_server::start_integrated(&settings, Some(dir.to_owned())).unwrap();
        link.send(ServerboundPacket::Hello { protocol: PROTOCOL_VERSION, username: settings.username.clone() })
            .unwrap();
        let mut play = Play::new(User::new(settings.username), true);
        play.connect(Arc::new(link));
        let mut session = Session { server: Some(Box::new(server)), play };
        session.until("the server lets the player in", 200, |p| p.player.is_some() && p.screen.is_none());
        session
    }

    /// How many ticks the server has run.
    pub fn server_ticks(&self) -> u64 {
        self.server.as_ref().map_or(0, |s| s.status().ticks)
    }

    /// One client tick, then the rest of the 50 ms.
    pub fn step(&mut self) {
        let started = Instant::now();
        self.play.tick(None, &mut NoFrame);
        if let Some(rest) = Duration::from_millis(50).checked_sub(started.elapsed()) {
            std::thread::sleep(rest);
        }
    }

    /// Steps until `done`, failing once the server has run `ticks` more ticks, or after ten times as long (two minutes
    /// at least) on the clock.
    pub fn until(&mut self, what: &str, ticks: u64, mut done: impl FnMut(&Play) -> bool) {
        let start = self.server_ticks();
        let limit = Instant::now() + (Duration::from_millis(50) * ticks as u32 * 10).max(Duration::from_secs(120));
        while !done(&self.play) {
            let ran = self.server_ticks() - start;
            assert!(ran < ticks, "the server ran {ran} ticks without {what}");
            assert!(Instant::now() < limit, "the server stopped ticking: still waiting until {what}");
            self.step();
        }
    }

    pub fn steps(&mut self, n: usize) {
        for _ in 0..n {
            self.step();
        }
    }

    /// Where the player's feet are.
    pub fn feet(&self) -> (f64, f64, f64) {
        let p = self.play.player_ref().unwrap();
        (p.x, p.bb.y0, p.z)
    }

    /// Whether a block can be walked or placed into: air or water.
    pub fn open(&self, x: i32, y: i32, z: i32) -> bool {
        matches!(self.tile(x, y, z), 0 | 8 | 9)
    }

    pub fn tile(&self, x: i32, y: i32, z: i32) -> i32 {
        self.play.level.as_ref().unwrap().level.get_tile(x, y, z)
    }

    /// Works the client's game mode, as `Play` does for a click.
    pub fn dig(&mut self, f: impl FnOnce(&mut MultiPlayerGameMode, &mut Ctx)) {
        let link = self.play.link();
        let mut game_mode = self.play.game_mode.take().unwrap();
        self.play.with_player(|player, cl| {
            f(&mut game_mode, &mut Ctx { link: link.as_deref(), level: &mut cl.level, player });
        });
        self.play.game_mode = Some(game_mode);
    }

    /// Aims at a block's face, as the crosshair would.
    pub fn aim(&mut self, x: i32, y: i32, z: i32, face: i32) {
        let pos = Vec3::new(x as f64 + 0.5, y as f64 + 1.0, z as f64 + 0.5);
        self.play.hit_result = Some(HitResult::Tile { x, y, z, face, pos });
    }

    /// Leaves as the client does when it quits, and stops the server, which saves.
    pub fn quit(mut self) {
        if let Some(link) = self.play.link() {
            let _ = link.send(ServerboundPacket::Disconnect { reason: "Quitting".into() });
            link.close_after_flush();
        }
        std::thread::sleep(Duration::from_millis(200));
        self.server.take().unwrap().stop();
    }
}
