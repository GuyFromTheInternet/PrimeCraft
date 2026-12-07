//! b1.7.3's light in exact runs ([`LightMode::B173`]) against b1.7.3's own, every value: the scenes of
//! `light_parity.rs`, stage by stage, with the light b1.7.3 actually leaves, stale places included.
//!
//! Regenerate the data with (see tools/java-ref/LightRef.java; it writes both files of each scene):
//!
//! ```sh
//! "C:/Program Files/Java/jdk-25/bin/java.exe" -cp D:/Downoloads/MinecraftMod/minecraft/bin \
//!   tools/java-ref/LightRef.java data crates/world/tests/data
//! ```
//!
//! Each scene has two files. `light_<scene>.bin.gz` (WP08's) holds the 5 × 5 chunks' blocks and the stages' edits,
//! and for the 3 × 3 compared chunks the settled light and b1.7.3's natural light after each stage.
//! `light_<scene>_natural.bin.gz` (WP24's) holds b1.7.3's light for all 25 chunks: whole after generation and
//! population, then as diffs after each stage, with the boxes queued before each drain and the calls the drain took.
//!
//! Population is not ported yet (WP09), so the test starts from b1.7.3's light after it: each chunk comes in with
//! the light and heightmap in the natural file. From there everything is the port's: each stage's edits are made with
//! the same level calls, the same boxes are queued, and the light is drained as `LightRef` drains it, until
//! `update_lights` answers false. After each stage every value of every loaded chunk must equal b1.7.3's: heightmap,
//! sky light and block light. That includes the lava b1.7.3 never lit, which the engine would light: 18, 165 and 1859
//! block values per stage in the overworld, the caves and the Nether.

mod light_data;

use light_data::*;
use pc_world::chunk::{FlatChunk, LevelChunk};
use pc_world::level::Level;
use pc_world::light::{LightLayer, LightMode};

/// A loaded chunk's heightmap, sky light and block light, as b1.7.3 leaves them; light one value per place.
#[derive(Clone)]
struct ChunkState {
    heightmap: Vec<u8>,
    sky: Vec<u8>,
    block: Vec<u8>,
}

/// Where two arrays differ, for messages.
fn differences(what: &str, ours: &[u8], java: &[u8]) -> Option<String> {
    let at: Vec<usize> = (0..ours.len()).filter(|&i| ours[i] != java[i]).collect();
    if at.is_empty() {
        return None;
    }
    let first: Vec<String> = at
        .iter()
        .take(8)
        .map(|&i| {
            if ours.len() == 256 {
                format!("({}, {}) ours {} java {}", i & 15, i >> 4, ours[i], java[i])
            } else {
                format!("({}, {}, {}) ours {} java {}", i >> 11, i & 127, i >> 7 & 15, ours[i], java[i])
            }
        })
        .collect();
    Some(format!("{what} differs at {} places, first {first:?}", at.len()))
}

/// Drains the light as LightRef does, answering how many calls it took.
fn drain(level: &mut Level) -> i32 {
    let mut calls = 0;
    loop {
        calls += 1;
        if !level.update_lights() {
            return calls;
        }
    }
}

/// What one scene showed, for the summary line and the stale counts.
#[derive(Default)]
struct Tally {
    stages: usize,
    values: usize,
    boxes: usize,
    calls: i32,
    /// For each stage, the sky and block values in the compared chunks where b1.7.3's light (and ours) is not the
    /// settled light.
    stale: Vec<(usize, usize)>,
}

fn run_scene(scene_file: &str, natural_file: &str) -> Tally {
    let (scene_data, mut input) = Scene::open(scene_file);
    let scene = scene_data.name.clone();
    let mut natural = Input::open(natural_file);
    assert_eq!(natural.take(8), b"PCNATUR1");
    assert_eq!(natural.utf(), scene);

    let mut level = scene_data.level();
    level.set_light_mode(LightMode::B173);
    assert_eq!(level.light_mode(), LightMode::B173);
    let loaded = scene_data.loaded_positions();
    let mut java: Vec<ChunkState> = Vec::new();
    for (i, &(cx, cz)) in loaded.iter().enumerate() {
        let heightmap = natural.take(256).to_vec();
        let mut flat = FlatChunk::zeroed();
        flat.blocks.copy_from_slice(&scene_data.chunks[i].1.blocks);
        flat.data.copy_from_slice(&scene_data.chunks[i].1.data);
        flat.sky_light.copy_from_slice(natural.take(16384));
        flat.block_light.copy_from_slice(natural.take(16384));
        let mut chunk = LevelChunk::from_flat(cx, cz, &flat);
        chunk.heightmap.copy_from_slice(&heightmap);
        chunk.min_height = chunk.lowest_height();
        level.insert_chunk(Box::new(chunk));
        java.push(ChunkState {
            heightmap,
            sky: light_of(&level, cx, cz, LightLayer::Sky),
            block: light_of(&level, cx, cz, LightLayer::Block),
        });
    }

    let compared = scene_data.compared_positions();
    let mut settled: Vec<[Vec<u8>; 2]> = Vec::new();
    let mut tally = Tally::default();
    let stages = input.int();
    assert_eq!(natural.int(), stages, "{scene}: the two files have different stages");
    for stage in 0..stages {
        let name = input.utf();
        let ops = input.int();
        for _ in 0..ops {
            let kind = input.u8();
            let [x, y, z, tile, data] = std::array::from_fn(|_| input.int());
            match kind {
                0 => level.set_tile_and_data_raw(x, y, z, tile, data),
                1 => level.set_tile(x, y, z, tile),
                2 => level.set_tile_and_data(x, y, z, tile, data),
                3 => level.set_tile_no_update(x, y, z, tile),
                4 => level.set_data_no_update(x, y, z, data),
                k => panic!("op kind {k}"),
            };
        }

        // The queue and the drain.
        assert_eq!(natural.utf(), name, "{scene}: the two files' stages differ");
        let pending = natural.int() as usize;
        let calls = natural.int();
        assert_eq!(level.get_pending_light_updates(), pending, "{scene} / {name}: boxes queued before the drain");
        let ours_calls = drain(&mut level);
        assert_eq!(ours_calls, calls, "{scene} / {name}: update_lights calls to drain");
        tally.boxes += pending;
        tally.calls += calls;

        // Every loaded chunk against b1.7.3's light.
        let mut failures = Vec::new();
        for (k, &(cx, cz)) in loaded.iter().enumerate() {
            let state = &mut java[k];
            state.heightmap = natural.apply_diff(&state.heightmap).0;
            state.sky = natural.apply_diff(&state.sky).0;
            state.block = natural.apply_diff(&state.block).0;
            let chunk = level.get_chunk(cx, cz).expect("loaded");
            let where_ = format!("{scene} / {name}, chunk ({cx}, {cz})");
            let ours = [
                (&chunk.heightmap[..], &state.heightmap[..], "heightmap"),
                (&light_of(&level, cx, cz, LightLayer::Sky)[..], &state.sky[..], "sky light"),
                (&light_of(&level, cx, cz, LightLayer::Block)[..], &state.block[..], "block light"),
            ]
            .map(|(ours, java, what)| differences(what, ours, java));
            failures.extend(ours.into_iter().flatten().map(|d| format!("{where_}: {d}")));
            tally.values += 2 * 32768;
        }

        // The compared chunks against WP08's file: the same blocks, heightmap and natural light, and the stale
        // places counted against the settled light.
        let mut stale = (0, 0);
        for (k, &(cx, cz)) in compared.iter().enumerate() {
            let where_ = format!("{scene} / {name}, chunk ({cx}, {cz})");
            let hash = input.long();
            let heightmap = input.take(256).to_vec();
            let chunk = level.get_chunk(cx, cz).expect("loaded");
            assert_eq!(fnv(&chunk.to_flat().blocks), hash, "{where_}: blocks differ from Java's after the edits");
            assert_eq!(&chunk.heightmap[..], &heightmap[..], "{where_}: heightmap");
            let mut now: [Vec<u8>; 2] = [Vec::new(), Vec::new()];
            for (layer_index, layer) in [LightLayer::Sky, LightLayer::Block].into_iter().enumerate() {
                let java_settled =
                    if input.u8() == 0 { input.nibbles() } else { input.apply_diff(&settled[k][layer_index]).0 };
                let (java_natural, natural_differs) = input.apply_diff(&java_settled);
                let ours = light_of(&level, cx, cz, layer);
                if let Some(d) = differences(&format!("{layer:?} light against WP08's natural"), &ours, &java_natural) {
                    failures.push(format!("{where_}: {d}"));
                }
                let differs = (0..32768).filter(|&i| ours[i] != java_settled[i]).count();
                assert_eq!(differs, natural_differs, "{where_}: {layer:?} places off the settled light");
                match layer {
                    LightLayer::Sky => stale.0 += differs,
                    LightLayer::Block => stale.1 += differs,
                }
                now[layer_index] = java_settled;
            }
            if stage == 0 {
                settled.push(now);
            } else {
                settled[k] = now;
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
        tally.stale.push(stale);
        tally.stages += 1;
    }
    assert_eq!(input.at, input.bytes.len(), "{scene}: trailing data");
    assert_eq!(natural.at, natural.bytes.len(), "{scene}: trailing natural data");
    eprintln!(
        "{scene}: {} stages, {} light values equal to b1.7.3's own; {} boxes drained in {} calls; stale against the \
         settled light per stage (sky, block): {:?}",
        tally.stages, tally.values, tally.boxes, tally.calls, tally.stale
    );
    tally
}

#[test]
fn overworld_terrain_and_built_scenes() {
    let t = run_scene("light_overworld.bin.gz", "light_overworld_natural.bin.gz");
    assert_eq!(t.stages, 16);
    // The lava in the terrain that nothing asked to light stays dark in every stage, as in b1.7.3.
    assert_eq!(t.stale, vec![(0, 18); 16]);
}

#[test]
fn caves_opened_to_the_sky() {
    let t = run_scene("light_caves.bin.gz", "light_caves_natural.bin.gz");
    assert_eq!(t.stages, 3);
    assert_eq!(t.stale, vec![(0, 165); 3]);
}

#[test]
fn nether_under_its_ceiling() {
    let t = run_scene("light_nether.bin.gz", "light_nether_natural.bin.gz");
    assert_eq!(t.stages, 3);
    assert_eq!(t.stale, vec![(0, 1859); 3]);
}

/// The caves scene's chunks, unlit, in a level keeping the light `mode` says.
fn caves_level(mode: LightMode) -> (Scene, Level) {
    let (scene_data, _) = Scene::open("light_caves.bin.gz");
    let mut level = scene_data.level();
    level.set_light_mode(mode);
    for i in 0..scene_data.chunks.len() {
        level.insert_chunk(scene_data.chunk(i));
    }
    (scene_data, level)
}

/// Queues 1200 boxes of one place each in the air, two blocks apart so that none joins another, and none changing
/// any light.
fn queue_1200_boxes(scene_data: &Scene, level: &mut Level) {
    let [x0, z0, ..] = scene_data.compared;
    let places = (0..6)
        .flat_map(|y| (0..15).flat_map(move |x| (0..15).map(move |z| (x0 * 16 + x * 2, 100 + y * 3, z0 * 16 + z * 2))));
    for (x, y, z) in places.take(1200) {
        level.update_light(LightLayer::Block, x, y, z, x, y, z);
    }
    assert_eq!(level.get_pending_light_updates(), 1200);
}

/// A level in b1.7.3's mode changes no light when a chunk comes in, and its drain answers true while boxes are left,
/// 499 a call. The engine does everything in one call and answers false.
#[test]
fn the_drain_takes_499_boxes_a_call_and_nothing_else_lights() {
    let (scene_data, mut level) = caves_level(LightMode::B173);
    // The chunks came in unlit, and nothing lights them.
    let before: Vec<Vec<u8>> = all_light(&level, &scene_data.loaded_positions());
    assert!(!level.update_lights(), "nothing was queued");
    assert_eq!(all_light(&level, &scene_data.loaded_positions()), before, "a chunk was lit on coming in");

    queue_1200_boxes(&scene_data, &mut level);
    assert!(level.update_lights());
    assert_eq!(level.get_pending_light_updates(), 1200 - 499);
    assert!(level.update_lights());
    assert_eq!(level.get_pending_light_updates(), 1200 - 2 * 499);
    assert!(!level.update_lights());
    assert_eq!(level.get_pending_light_updates(), 0);

    let (scene_data, mut level) = caves_level(LightMode::Engine);
    assert!(!level.update_lights());
    assert_ne!(all_light(&level, &scene_data.loaded_positions()), before, "the engine lights new chunks");
    queue_1200_boxes(&scene_data, &mut level);
    assert!(!level.update_lights());
    assert_eq!(level.get_pending_light_updates(), 0);
}

#[test]
#[should_panic(expected = "before its first chunk")]
fn the_light_mode_is_chosen_before_chunks_come_in() {
    let (_, mut level) = caves_level(LightMode::Engine);
    level.set_light_mode(LightMode::B173);
}
