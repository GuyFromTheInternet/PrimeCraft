//! A level conflict in singleplayer: another copy of the game takes the world, and the client leaves for
//! `LevelConflictScreen` (`common` has the session). Its own file, so it runs in a process of its own: the
//! singleplayer test beside it switches the whole process to exact runs.

mod common;

use common::{Session, world_dir};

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
    s.until("the level conflict screen opens", 600, |p| {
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
