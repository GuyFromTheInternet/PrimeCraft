//! Singleplayer end to end: the client's play half joins the integrated server over the in-memory link, as the game
//! does (`common`). It stands on the spawn area, walks, digs a block and picks it up, puts it back, and leaves. The
//! world is saved; a second session on the same folder finds the block and the player where they were left.
//!
//! It runs exact (`pc_core::randoms`), so the spawn and the land round it are the same on every run. The switch is the
//! whole process's: this file keeps to this one test.

mod common;

use common::{Session, world_dir};
use pc_client::game::play::{NoFrame, Screen};
use pc_client::player::Input;

#[test]
fn singleplayer_plays() {
    pc_core::randoms::set_exact(true);
    let dir = world_dir("plays");

    let mut s = Session::start(&dir);
    // It joins standing on the spawn: a new world's spawn is on sand, and the player starts a block above it, at
    // the column's middle (b1.7.3's `moveTo` put the eyes, not the feet, at the spawn's y + 1). The chunks round it
    // are there before it moves, so it drops onto the sand and stays at the middle.
    let (x0, y0, z0) = s.feet();
    s.until("the player lands", 200, |p| p.player_ref().is_some_and(|p| p.on_ground));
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
    let start = s.server_ticks();
    while s.tile(tx, ty, tz) != 0 {
        assert!(s.server_ticks() - start < 600, "the sand at ({tx}, {ty}, {tz}) never broke");
        s.step();
        s.dig(|gm, ctx| gm.continue_destroy_block(ctx, tx, ty, tz, 1));
    }
    s.play.set_screen(None);
    s.until("the dug sand is picked up", 200, |p| {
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
    s.until("the player stands or swims again", 200, |p| p.player_ref().is_some_and(|p| p.on_ground || p.was_in_water));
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
