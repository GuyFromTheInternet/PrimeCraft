//! Singleplayer end to end: the client's play half (no window, no GPU) joins the integrated server over the in-memory
//! link, as the game does. It stands on the spawn area, walks, digs a block and picks it up, puts it back, and leaves.
//! The world is saved; a second session on the same folder finds the block and the player where they were left.
//!
//! Both sides run in real time, the server on its own thread at 20 ticks a second and the client stepped every 50 ms,
//! so the server's checks on digging time and distance see what they would in play.

use pc_client::game::play::{NoFrame, Play, Screen};
use pc_client::gamemode::{Ctx, MultiPlayerGameMode};
use pc_client::player::Input;
use pc_client::user::User;
use pc_core::phys::{HitResult, Vec3};
use pc_protocol::{LocalServer, PROTOCOL_VERSION, ServerboundPacket, WorldSettings};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

const SEED: i64 = 42;

/// A folder of its own under the build's temporary folder, empty.
fn world_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pc-singleplayer-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// One session: the integrated server on `dir` and the client joined to it.
struct Session {
    server: Option<Box<dyn LocalServer>>,
    play: Play,
}

impl Session {
    fn start(dir: &Path) -> Session {
        let settings =
            WorldSettings { name: "sp".into(), level_name: None, seed: SEED, username: "Tester".into(), start_time: 0 };
        let (server, link) = pc_server::start_integrated(&settings, Some(dir.to_owned())).unwrap();
        link.send(ServerboundPacket::Hello { protocol: PROTOCOL_VERSION, username: settings.username.clone() })
            .unwrap();
        let mut play = Play::new(User::new(settings.username), true);
        play.connect(Arc::new(link));
        let mut session = Session { server: Some(Box::new(server)), play };
        session.until("the server lets the player in", 120, |p| p.player.is_some() && p.screen.is_none());
        session
    }

    /// One client tick, then the rest of the 50 ms.
    fn step(&mut self) {
        let started = Instant::now();
        self.play.tick(None, &mut NoFrame);
        if let Some(rest) = Duration::from_millis(50).checked_sub(started.elapsed()) {
            std::thread::sleep(rest);
        }
    }

    /// Steps until `done`, failing after `seconds`.
    fn until(&mut self, what: &str, seconds: u64, mut done: impl FnMut(&Play) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(seconds);
        while !done(&self.play) {
            assert!(Instant::now() < deadline, "timed out waiting until {what}");
            self.step();
        }
    }

    fn steps(&mut self, n: usize) {
        for _ in 0..n {
            self.step();
        }
    }

    /// Where the player's feet are.
    fn feet(&self) -> (f64, f64, f64) {
        let p = self.play.player_ref().unwrap();
        (p.x, p.bb.y0, p.z)
    }

    /// Whether a block can be walked or placed into: air or water.
    fn open(&self, x: i32, y: i32, z: i32) -> bool {
        matches!(self.tile(x, y, z), 0 | 8 | 9)
    }

    fn tile(&self, x: i32, y: i32, z: i32) -> i32 {
        self.play.level.as_ref().unwrap().level.get_tile(x, y, z)
    }

    /// Works the client's game mode, as `Play` does for a click.
    fn dig(&mut self, f: impl FnOnce(&mut MultiPlayerGameMode, &mut Ctx)) {
        let link = self.play.link();
        let mut game_mode = self.play.game_mode.take().unwrap();
        self.play.with_player(|player, cl| {
            f(&mut game_mode, &mut Ctx { link: link.as_deref(), level: &mut cl.level, player });
        });
        self.play.game_mode = Some(game_mode);
    }

    /// Aims at a block's face, as the crosshair would.
    fn aim(&mut self, x: i32, y: i32, z: i32, face: i32) {
        let pos = Vec3::new(x as f64 + 0.5, y as f64 + 1.0, z as f64 + 0.5);
        self.play.hit_result = Some(HitResult::Tile { x, y, z, face, pos });
    }

    /// Leaves as the client does when it quits, and stops the server, which saves.
    fn quit(mut self) {
        if let Some(link) = self.play.link() {
            let _ = link.send(ServerboundPacket::Disconnect { reason: "Quitting".into() });
            link.close_after_flush();
        }
        std::thread::sleep(Duration::from_millis(200));
        self.server.take().unwrap().stop();
    }
}

#[test]
fn singleplayer_plays() {
    let dir = world_dir("plays");

    let mut s = Session::start(&dir);
    // It joins standing on the spawn: a new world's spawn is on sand, and the player starts a block above it, at
    // the column's middle (b1.7.3's `moveTo` put the eyes, not the feet, at the spawn's y + 1). The chunks round it
    // are there before it moves, so it drops onto the sand and stays at the middle.
    let (x0, y0, z0) = s.feet();
    s.until("the player lands", 10, |p| p.player_ref().is_some_and(|p| p.on_ground));
    s.steps(5);
    let (x, y, z) = s.feet();
    assert!((x - x0).abs() < 1e-9 && (z - z0).abs() < 1e-9, "pushed from ({x0}, {y0}, {z0}) to ({x}, {y}, {z})");
    assert!(x.fract().abs() == 0.5 && z.fract().abs() == 0.5, "not at a column's middle: ({x}, {y}, {z})");
    assert_eq!(y, y.floor(), "not standing on a block's top: {y}");
    let (bx, by, bz) = (x.floor() as i32, y as i32, z.floor() as i32);
    let level = &s.play.level.as_ref().unwrap().level;
    let near = (-1..=1).flat_map(|i| (-1..=1).map(move |j| (i, j)));
    let missing: Vec<_> = near.filter(|(i, j)| !level.has_chunk((bx >> 4) + i, (bz >> 4) + j)).collect();
    assert!(missing.is_empty(), "chunks missing round the player: {missing:?}");
    const SAND: i32 = 12;
    assert_eq!(s.tile(bx, by - 1, bz), SAND, "the spawn is on sand");

    // It digs the sand it stands on. The server breaks it too, and the sand it drops is the player's when it falls
    // into the hole onto it.
    // There is no window, so no mouse to hold down, and a tick with no mouse lets go of the button. So a screen is
    // open while digging, which keeps the tick off the button, and the test works the client's game mode as the
    // held button would: a blow, then a tick of digging each tick till the block breaks.
    let (tx, ty, tz) = (bx, by - 1, bz);
    s.play.set_screen(Some(Screen::Chat));
    s.dig(|gm, ctx| gm.start_destroy_block(ctx, tx, ty, tz, 1));
    let deadline = Instant::now() + Duration::from_secs(30);
    while s.tile(tx, ty, tz) != 0 {
        assert!(Instant::now() < deadline, "the sand at ({tx}, {ty}, {tz}) never broke");
        s.step();
        s.dig(|gm, ctx| gm.continue_destroy_block(ctx, tx, ty, tz, 1));
    }
    s.play.set_screen(None);
    s.until("the dug sand is picked up", 10, |p| {
        p.player_ref().is_some_and(|p| p.inventory.items[0].as_ref().is_some_and(|i| i.id == SAND && i.count == 1))
    });
    // Water may run in from a shore.
    assert!(s.open(tx, ty, tz), "the server put back block {} for the sand", s.tile(tx, ty, tz));

    // It puts the sand on top of a column beside the hole that has room for it, and walks the other way.
    let around = [(1, 0), (0, 1), (-1, 0), (0, -1), (1, 1), (-1, 1), (-1, -1), (1, -1)];
    let (dx, dz) = *around
        .iter()
        .find(|&&(dx, dz)| !s.open(tx + dx, ty, tz + dz) && s.open(tx + dx, ty + 1, tz + dz))
        .expect("a column beside the hole with room on top");
    let (px, py, pz) = (tx + dx, ty, tz + dz);
    let placed = py + 1;
    s.aim(px, py, pz, 1);
    s.play.handle_mouse_click(1, &mut NoFrame);
    s.steps(20);
    assert_eq!(s.tile(px, placed, pz), SAND, "the sand placed at ({px}, {placed}, {pz}) did not stay");
    assert!(s.play.player_ref().unwrap().inventory.items[0].is_none(), "the sand is still in hand");

    // It walks: jumps out of the hole and goes on for a second the other way, and the server leaves it there.
    let (hx, _, hz) = s.feet();
    // It goes a way with room to walk: out of the hole and on for three blocks, a jump up at most.
    let clear = |&&(wx, wz): &&(i32, i32)| {
        (wx, wz) != (dx, dz)
            && (1..=3).all(|k| s.open(tx + k * wx, ty + 1, tz + k * wz) && s.open(tx + k * wx, ty + 2, tz + k * wz))
    };
    let (wx, wz) = *[(-dx, -dz)].iter().chain(around.iter()).find(clear).expect("a way to walk from the hole");
    // b1.7.3 walks forward along (-sin(yRot), cos(yRot)).
    let y_rot = (-wx as f32).atan2(wz as f32).to_degrees();
    s.play.with_player(|p, _| {
        p.y_rot = y_rot;
        p.input = Box::new(Input { ya: 1.0, jumping: true, ..Input::default() });
    });
    s.steps(20);
    s.play.with_player(|p, _| p.input = Box::new(Input::default()));
    s.until("the player stands or swims again", 10, |p| p.player_ref().is_some_and(|p| p.on_ground || p.was_in_water));
    s.steps(20);
    // Water may have run into the hole.
    let hole = s.tile(tx, ty, tz);
    let (wx, wy, wz) = s.feet();
    let walked = ((wx - hx).powi(2) + (wz - hz).powi(2)).sqrt();
    assert!(walked > 2.0, "walked only {walked} blocks, from ({hx}, {ty}, {hz}) to ({wx}, {wy}, {wz})");
    s.quit();

    // The world was saved: the next session finds the hole, the sand placed and the player where it stood.
    let mut s = Session::start(&dir);
    s.steps(5);
    assert!(matches!(s.tile(tx, ty, tz), 0 | 8 | 9) && matches!(hole, 0 | 8 | 9), "the hole was not saved");
    assert_eq!(s.tile(px, placed, pz), SAND, "the placed sand was not saved");
    let (lx, ly, lz) = s.feet();
    let moved = ((lx - wx).powi(2) + (ly - wy).powi(2) + (lz - wz).powi(2)).sqrt();
    assert!(moved < 0.01, "the player left at ({wx}, {wy}, {wz}) came back at ({lx}, {ly}, {lz})");
    s.quit();
    let _ = std::fs::remove_dir_all(&dir);
}

/// Another copy of the game takes the world: it writes its own time into `session.lock`. The server's next save finds
/// it, saves nothing, and tells the client, which leaves the level for `LevelConflictScreen`, as b1.7.3's
/// single-player game did on catching `LevelConflictException`.
#[test]
fn a_level_conflict_opens_its_screen() {
    let dir = world_dir("conflict");
    let mut s = Session::start(&dir);
    let lock = dir.join("session.lock");
    let ours = std::fs::read(&lock).unwrap();
    let theirs = (i64::from_be_bytes(ours.as_slice().try_into().unwrap()) + 1000).to_be_bytes();
    std::fs::write(&lock, theirs).unwrap();
    let level_dat = std::fs::read(dir.join("level.dat")).unwrap();

    // The level saves every 40 ticks.
    s.until("the level conflict screen opens", 30, |p| {
        p.screen.as_deref().is_some_and(|screen| {
            (screen as &dyn std::any::Any).is::<pc_client::gui::level_conflict_screen::LevelConflictScreen>()
        })
    });
    assert!(s.play.level.is_none(), "the client left the level");
    s.steps(5);
    s.server.take().unwrap().stop();
    assert_eq!(std::fs::read(&lock).unwrap(), theirs, "the lock is still the other game's");
    assert_eq!(std::fs::read(dir.join("level.dat")).unwrap(), level_dat, "nothing was saved after");
    let _ = std::fs::remove_dir_all(&dir);
}
