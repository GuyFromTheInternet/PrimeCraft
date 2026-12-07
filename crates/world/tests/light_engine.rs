//! The light engine on its own terms, on the overworld chunks of tests/data/light_overworld.bin.gz: the light does not
//! depend on the order chunks come in, on when the engine runs, or on whether a worker lit a chunk first; chunks that
//! leave and come back join their neighbours again; and random edits leave every place on LightUpdate's rule, which
//! has one fixed point, so that is the light b1.7.3 converges to.

mod light_data;

use light_data::*;
use pc_core::JavaRandom;
use pc_world::chunk::{FlatChunk, LevelChunk};
use pc_world::level::Level;
use pc_world::light::{ChunkLightScratch, LightState, light_chunk};

const OVERWORLD: &str = "light_overworld.bin.gz";

/// The scene's chunks put in all at once, then lit.
fn settled_level(scene: &Scene) -> Level {
    let mut level = scene.level();
    for i in 0..scene.chunks.len() {
        level.insert_chunk(scene.chunk(i));
    }
    level.update_lights();
    level
}

/// A level with the same blocks and heightmaps as `level`, lit from nothing.
fn relit_from_nothing(level: &Level, scene: &Scene) -> Level {
    let mut fresh = scene.level();
    for (cx, cz) in scene.loaded_positions() {
        let chunk = level.get_chunk(cx, cz).expect("loaded");
        let old = chunk.to_flat();
        let mut flat = FlatChunk::zeroed();
        flat.blocks.copy_from_slice(&old.blocks);
        flat.data.copy_from_slice(&old.data);
        let mut copy = LevelChunk::from_flat(cx, cz, &flat);
        copy.heightmap = chunk.heightmap;
        copy.min_height = chunk.min_height;
        fresh.insert_chunk(Box::new(copy));
    }
    fresh.update_lights();
    fresh
}

/// Checks that every loaded place is on the rule and the light is what lighting the same blocks from nothing gives.
fn assert_settled(level: &Level, scene: &Scene, what: &str) {
    let positions = scene.loaded_positions();
    assert_eq!(inconsistent_anywhere(level, &positions, false), 0, "{what}: places off the rule");
    let fresh = relit_from_nothing(level, scene);
    assert!(all_light(level, &positions) == all_light(&fresh, &positions), "{what}: not the light lit from nothing");
}

#[test]
fn light_is_the_same_whatever_order_chunks_come_in() {
    let (scene, _) = Scene::open(OVERWORLD);
    let positions = scene.loaded_positions();
    let reference = settled_level(&scene);
    assert_eq!(inconsistent_anywhere(&reference, &positions, false), 0);
    let want = all_light(&reference, &positions);

    // One at a time, x-major, the engine running after each: each chunk after the first comes in beside lit ones.
    let mut level = scene.level();
    for i in 0..scene.chunks.len() {
        level.insert_chunk(scene.chunk(i));
        level.update_lights();
    }
    assert!(all_light(&level, &positions) == want, "one at a time");

    // In a shuffled order, the engine running after some of them.
    let mut r = JavaRandom::new(8);
    let mut order: Vec<usize> = (0..scene.chunks.len()).collect();
    for i in (1..order.len()).rev() {
        order.swap(i, r.next_int_bounded(i as i32 + 1) as usize);
    }
    let mut level = scene.level();
    for (n, &i) in order.iter().enumerate() {
        level.insert_chunk(scene.chunk(i));
        if r.next_int_bounded(3) == 0 || n == order.len() - 1 {
            level.update_lights();
        }
    }
    assert!(all_light(&level, &positions) == want, "shuffled");
}

#[test]
fn chunks_lit_by_a_worker_join_to_the_same_light() {
    let (scene, _) = Scene::open(OVERWORLD);
    let positions = scene.loaded_positions();
    let want = all_light(&settled_level(&scene), &positions);
    let mut scratch = ChunkLightScratch::new();
    let mut level = scene.level();
    for i in 0..scene.chunks.len() {
        let mut chunk = scene.chunk(i);
        light_chunk(&mut chunk, false, &mut scratch);
        assert_eq!(chunk.light_state, LightState::Alone);
        level.insert_chunk(chunk);
    }
    level.update_lights();
    assert_eq!(level.light_engine().stats.chunks_lit, 0, "the engine lit a chunk a worker had lit");
    assert!(all_light(&level, &positions) == want);
    assert!(positions.iter().all(|&(cx, cz)| level.get_chunk(cx, cz).unwrap().light_state == LightState::Joined));
}

#[test]
fn a_chunk_that_comes_back_joins_its_neighbours_again() {
    let (scene, _) = Scene::open(OVERWORLD);
    let mut level = settled_level(&scene);
    let [kx0, kz0, ..] = scene.compared;
    let (cx, cz) = (kx0 + 1, kz0 + 1);
    let ground = |level: &Level, x: i32, z: i32| level.get_heightmap(x, z);

    // The middle chunk leaves. Its west neighbour gets a column of glowstone against the border, and loses the ground
    // by the border to the south, so the light the middle chunk took in from it there changes both ways.
    let away = level.remove_chunk(cx, cz).expect("loaded");
    let x = cx * 16 - 1;
    let g = ground(&level, x, cz * 16 + 4);
    for y in g - 6..g + 2 {
        level.set_tile_and_data_raw(x, y, cz * 16 + 4, 89, 0);
    }
    let g = ground(&level, x, cz * 16 + 12);
    for y in g - 10..g {
        for z in cz * 16 + 10..cz * 16 + 14 {
            level.set_tile_and_data_raw(x, y, z, 0, 0);
        }
    }
    level.update_lights();
    assert_eq!(away.light_state, LightState::Joined);
    level.insert_chunk(away);
    level.update_lights();
    assert_settled(&level, &scene, "middle chunk back");

    // A glowstone wall on the middle chunk's east border lights the chunk beyond; that chunk leaves, the wall goes,
    // and the chunk comes back holding light the wall no longer gives.
    let x = cx * 16 + 15;
    for z in cz * 16 + 2..cz * 16 + 14 {
        let g = ground(&level, x, z);
        for y in g..g + 4 {
            level.set_tile_and_data_raw(x, y, z, 89, 0);
        }
    }
    level.update_lights();
    let away = level.remove_chunk(cx + 1, cz).expect("loaded");
    for z in cz * 16 + 2..cz * 16 + 14 {
        for y in 0..128 {
            if level.get_tile(x, y, z) == 89 {
                level.set_tile_and_data_raw(x, y, z, 1, 0);
            }
        }
    }
    level.update_lights();
    level.insert_chunk(away);
    level.update_lights();
    assert_settled(&level, &scene, "east chunk back after the wall went");

    // `recalcHeightmap` on a loaded chunk rewrites its sky light straight down; the engine lights it again.
    level.recalc_heightmap(cx, cz);
    level.update_lights();
    assert_settled(&level, &scene, "heightmap worked out again");
}

#[test]
fn random_edits_keep_every_place_on_the_rule() {
    let (scene, _) = Scene::open(OVERWORLD);
    let mut level = settled_level(&scene);
    let positions = scene.loaded_positions();
    let [kx0, kz0, kx1, kz1] = scene.compared;
    let (w, d) = ((kx1 - kx0 + 1) * 16, (kz1 - kz0 + 1) * 16);
    // Air most, then what lets light through, what stops it, and what gives it.
    let tiles = [0, 0, 0, 0, 1, 1, 3, 9, 18, 20, 79, 89, 50, 11, 62, 91, 8, 44];
    let mut r = JavaRandom::new(20261207);
    for round in 0..24 {
        let edits = 1 + r.next_int_bounded(40);
        for _ in 0..edits {
            let x = kx0 * 16 + r.next_int_bounded(w);
            let z = kz0 * 16 + r.next_int_bounded(d);
            let y = match r.next_int_bounded(4) {
                0 => r.next_int_bounded(128),
                1 => 120 + r.next_int_bounded(8),
                _ => (level.get_heightmap(x, z) - 4 + r.next_int_bounded(8)).clamp(0, 127),
            };
            let tile = tiles[r.next_int_bounded(tiles.len() as i32) as usize];
            let data = r.next_int_bounded(6);
            let size = if r.next_int_bounded(4) == 0 { 1 + r.next_int_bounded(3) } else { 0 };
            for dx in 0..=size {
                for dy in 0..=size {
                    for dz in 0..=size {
                        let (px, py, pz) = (x + dx, (y + dy).min(127), z + dz);
                        if r.next_int_bounded(5) == 0 {
                            level.set_tile(px, py, pz, tile);
                        } else {
                            level.set_tile_and_data_raw(px, py, pz, tile, data);
                        }
                    }
                }
            }
            if r.next_int_bounded(8) == 0 {
                level.set_data_no_update(x, y, z, r.next_int_bounded(6));
            }
        }
        // Sometimes the engine runs after a few rounds of edits at once, as when the server falls behind.
        if r.next_int_bounded(3) != 0 {
            level.update_lights();
            assert_eq!(level.get_pending_light_updates(), 0);
            if round % 4 == 3 {
                assert_eq!(inconsistent_anywhere(&level, &positions, false), 0, "round {round}");
            }
        }
    }
    level.update_lights();
    assert_settled(&level, &scene, "after the random edits");
}
