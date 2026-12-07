//! The light engine against b1.7.3's light, every value: generated chunks (terrain, caves, the Nether under its
//! ceiling) and built scenes on them, after each stage of edits.
//!
//! Regenerate the data with (see tools/java-ref/LightRef.java):
//!
//! ```sh
//! "C:/Program Files/Java/jdk-25/bin/java.exe" -cp D:/Downoloads/MinecraftMod/minecraft/bin \
//!   tools/java-ref/LightRef.java data crates/world/tests/data
//! ```
//!
//! Each file holds a 5 × 5 square of chunks as b1.7.3 made and populated them, then stages of edits. For the 3 × 3
//! chunks in the middle, after each stage, it holds the blocks' hash, the heightmap, and two states of the light:
//!
//! - **settled**: b1.7.3's own `LightUpdate` run over every column until nothing changes, the light b1.7.3 converges
//!   to wherever it converges. pc-world must match it exactly.
//! - **natural**: what b1.7.3 actually leaves once its queue is drained. Where it differs from settled b1.7.3 leaves
//!   wrong light, and the test counts the places (WP08's report lists them).
//!
//! Here the chunks go into a level with only their blocks, so the engine lights them from nothing; then each stage's
//! edits are made with the same level calls and the engine runs once, as the server's tick would. Under the Nether's
//! ceiling sky light never moves, in b1.7.3 or here: it holds only what population's `recalcHeight` calls wrote, which
//! the file does not record for the outer chunks, so the compared chunks' sky light is taken from the file before the
//! first stage, and from then on must follow from the edits alone.

mod light_data;

use light_data::*;
use pc_world::level::Level;
use pc_world::light::LightLayer;

/// Where two light arrays differ, as `(x, y, z)` in the chunk, for messages.
fn first_differences(ours: &[u8], theirs: &[u8]) -> Vec<String> {
    (0..32768)
        .filter(|&i| ours[i] != theirs[i])
        .take(8)
        .map(|i| format!("({}, {}, {}) ours {} java {}", i >> 11, i & 127, i >> 7 & 15, ours[i], theirs[i]))
        .collect()
}

/// Prints each place where the light differs, with the blocks and our light round it.
fn dump(level: &Level, cx: i32, cz: i32, layer: LightLayer, ours: &[u8], java: &[u8]) {
    for i in (0..32768).filter(|&i| ours[i] != java[i]) {
        let (x, y, z) = (cx * 16 + (i >> 11) as i32, (i & 127) as i32, cz * 16 + (i >> 7 & 15) as i32);
        let around: Vec<String> = [(0, 0, 0), (0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1), (-1, 0, 0), (1, 0, 0)]
            .iter()
            .map(|&(dx, dy, dz)| {
                let (a, b, c) = (x + dx, y + dy, z + dz);
                format!(
                    "{}:{}/{}",
                    level.get_tile(a, b, c),
                    level.get_data(a, b, c),
                    level.get_brightness_layer(layer, a, b, c)
                )
            })
            .collect();
        eprintln!(
            "{layer:?} at ({x}, {y}, {z}): ours {} java {}; tile:data/light here, -y +y -z +z -x +x: {around:?}",
            ours[i], java[i]
        );
    }
}

/// What one scene showed, for the summary line.
#[derive(Default)]
struct Tally {
    stages: usize,
    values: usize,
    natural_sky: usize,
    natural_block: usize,
}

fn run_scene(file: &str) -> Tally {
    let (scene_data, mut input) = Scene::open(file);
    let scene = scene_data.name.clone();
    let has_ceiling = scene_data.has_ceiling;
    let mut level = scene_data.level();
    for i in 0..scene_data.chunks.len() {
        level.insert_chunk(scene_data.chunk(i));
    }
    level.update_lights();

    let compared = scene_data.compared_positions();
    let mut settled: Vec<[Vec<u8>; 2]> = Vec::new();
    let mut tally = Tally::default();
    let stages = input.int();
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
        level.update_lights();
        let mut failures = Vec::new();
        for (k, &(cx, cz)) in compared.iter().enumerate() {
            let where_ = format!("{scene} / {name}, chunk ({cx}, {cz})");
            let hash = input.long();
            let heightmap = input.take(256).to_vec();
            if stage == 0 && has_ceiling {
                // See the module docs: the Nether's heightmap is history too.
                level.get_chunk_mut(cx, cz).expect("loaded").heightmap.copy_from_slice(&heightmap);
            }
            let chunk = level.get_chunk(cx, cz).expect("loaded");
            assert_eq!(fnv(&chunk.to_flat().blocks), hash, "{where_}: blocks differ from Java's after the edits");
            assert_eq!(&chunk.heightmap[..], &heightmap[..], "{where_}: heightmap");
            let mut now: [Vec<u8>; 2] = [Vec::new(), Vec::new()];
            for (layer_index, layer) in [LightLayer::Sky, LightLayer::Block].into_iter().enumerate() {
                let java = if input.u8() == 0 { input.nibbles() } else { input.apply_diff(&settled[k][layer_index]).0 };
                let (_, natural_differs) = input.apply_diff(&java);
                if stage == 0 && has_ceiling && layer == LightLayer::Sky {
                    // See the module docs: the Nether's sky light is history, not light the engine works out.
                    let chunk = level.get_chunk_mut(cx, cz).expect("loaded");
                    for i in 0..32768 {
                        chunk.set_brightness_raw(
                            layer,
                            (i >> 11) as i32,
                            (i & 127) as i32,
                            (i >> 7 & 15) as i32,
                            java[i] as i32,
                        );
                    }
                }
                let ours = light_of(&level, cx, cz, layer);
                if ours != java && std::env::var_os("PC_LIGHT_DEBUG").is_some() {
                    dump(&level, cx, cz, layer, &ours, &java);
                }
                if ours != java {
                    failures.push(format!(
                        "{where_}: {layer:?} light differs from b1.7.3's settled light at {} places, first {:?}",
                        (0..32768).filter(|&i| ours[i] != java[i]).count(),
                        first_differences(&ours, &java)
                    ));
                }
                tally.values += 32768;
                match layer {
                    LightLayer::Sky => tally.natural_sky += natural_differs,
                    LightLayer::Block => tally.natural_block += natural_differs,
                }
                now[layer_index] = java;
            }
            if stage == 0 {
                settled.push(now);
            } else {
                settled[k] = now;
            }
            if !has_ceiling {
                assert_eq!(inconsistent(&level, cx, cz, true), 0, "{where_}: sky light off the rule");
            }
            assert_eq!(inconsistent(&level, cx, cz, false), 0, "{where_}: block light off the rule");
        }
        assert!(
            failures.is_empty(),
            "{}",
            failures.join(
                "
"
            )
        );
        tally.stages += 1;
    }
    assert_eq!(input.at, input.bytes.len(), "{scene}: trailing data");
    eprintln!(
        "{scene}: {} stages, {} light values equal to b1.7.3's settled light; b1.7.3's own light differs at {} sky and \
         {} block values summed over the stages",
        tally.stages, tally.values, tally.natural_sky, tally.natural_block
    );
    tally
}

#[test]
fn overworld_terrain_and_built_scenes() {
    let t = run_scene("light_overworld.bin.gz");
    assert_eq!(t.stages, 16);
    // b1.7.3 leaves 18 block light values wrong in every stage: lava in the terrain that nothing ever asked to light.
    assert_eq!((t.natural_sky, t.natural_block), (0, 18 * 16));
}

#[test]
fn caves_opened_to_the_sky() {
    let t = run_scene("light_caves.bin.gz");
    assert_eq!(t.stages, 3);
    assert_eq!((t.natural_sky, t.natural_block), (0, 165 * 3));
}

#[test]
fn nether_under_its_ceiling() {
    let t = run_scene("light_nether.bin.gz");
    assert_eq!(t.stages, 3);
    assert_eq!((t.natural_sky, t.natural_block), (0, 1859 * 3));
}
