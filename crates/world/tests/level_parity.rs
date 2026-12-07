//! The level core against the Java `Level` on a hand-built world: heightmaps and sky-light columns, reads, collision
//! boxes and ray picks, and a scripted run of block edits with every listener call and light request in order.
//!
//! Regenerate the data with (see tools/java-ref/WorldRef.java):
//!
//! ```sh
//! "C:/Program Files/Java/jdk-25/bin/java.exe" -cp D:/Downoloads/MinecraftMod/minecraft/bin \
//!   tools/java-ref/WorldRef.java level | gzip -9n > crates/world/tests/data/world_level.txt.gz.new
//! mv crates/world/tests/data/world_level.txt.gz.new crates/world/tests/data/world_level.txt.gz
//! ```
//!
//! The file is a script, read in order:
//! - `section build`: the 3 × 3 chunks round the origin are built from `terrain` (the same random as the Java) and
//!   their heightmaps worked out; the light requests that makes follow as `ev light` lines.
//! - `chunk`, `q`, `cubes`, `ray`: the chunks' state, then point reads, `getCubes` and `clip`.
//! - `section ops`: a listener is added, then each `op` line is done; the `ev` lines after it are the listener calls
//!   and light requests it made, in order, and `result` what the place reads after it.
//! - `section after`: the state and reads again.
//! - `section detached`: each `detached` chunk has its heightmap worked out before the level holds it, as a level
//!   source does with a chunk it has just made, and is then put in; its light requests and its state follow.
//!
//! Java's light requests only queue (nothing here runs the light engine), so the light in the chunks is what the
//! chunk code wrote itself, and pc-world's must be the same.
//!
//! One deviation is left out: the harness's raw edit (`setTileAndDataRaw`) on a chunk that is not loaded. Java's
//! `EmptyLevelChunk` does not override PrimeCraft's six-argument `setTileAndData`, so the edit runs the chunk code on a
//! throwaway empty chunk: nothing changes, but the listeners hear `setTilesDirty` at chunk-local coordinates and light
//! requests are made. pc-world changes nothing and tells no one, as for every other edit of a missing chunk.

mod common;

use common::*;
use pc_core::{EntityId, JavaRandom, Vec3};
use pc_world::chunk::LevelChunk;
use pc_world::dimension::DimensionKind;
use pc_world::entity::PlaceholderEntity;
use pc_world::level::{Level, LevelInfo, LevelListener, LevelSource, LightRequestHook};
use pc_world::light::LightLayer;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

type Log = Arc<Mutex<VecDeque<String>>>;

/// `WorldRef.terrain`: the blocks of chunk `(cx, cz)` in the flat layout.
fn terrain(cx: i32, cz: i32) -> Vec<u8> {
    let mut r = JavaRandom::new(20261207i64 + cx as i64 * 341873128712 + cz as i64 * 132897987541);
    let mut blocks = vec![0u8; 32768];
    for x in 0..16usize {
        for z in 0..16usize {
            let h = if r.next_int_bounded(50) == 0 { 0 } else { 30 + r.next_int_bounded(60) };
            for y in 0..h {
                let roll = r.next_int_bounded(100);
                let t = match roll {
                    0..5 => 0,
                    5..7 => 20,
                    7..9 => 30,
                    9..11 => 79,
                    11..13 => 89,
                    _ if y >= h - 1 => 2,
                    _ if y >= h - 4 => 3,
                    _ => 1,
                };
                blocks[x << 11 | z << 7 | y as usize] = t;
            }
            if r.next_int_bounded(8) == 0 {
                let y = h + 3 + r.next_int_bounded(20);
                let kinds = [1u8, 30, 20, 79, 89];
                blocks[x << 11 | z << 7 | y.min(127) as usize] = kinds[r.next_int_bounded(5) as usize];
            }
            if x == 5 && z == 9 {
                blocks[x << 11 | z << 7 | 127] = 1;
            }
        }
    }
    blocks
}

/// Writes each listener call as the Java `LogListener` prints it.
struct LogListener(Log);

impl LogListener {
    fn push(&self, line: String) {
        self.0.lock().unwrap().push_back(line);
    }
}

impl LevelListener for LogListener {
    fn tile_changed(&mut self, x: i32, y: i32, z: i32) {
        self.push(format!("tileChanged {x} {y} {z}"));
    }

    fn set_tiles_dirty(&mut self, x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32) {
        self.push(format!("setTilesDirty {x0} {y0} {z0} {x1} {y1} {z1}"));
    }

    fn sky_color_changed(&mut self) {
        self.push("skyColorChanged".to_owned());
    }

    fn play_streaming_music(&mut self, name: &str, x: i32, y: i32, z: i32) {
        self.push(format!("playStreamingMusic {name} {x} {y} {z}"));
    }

    fn tile_entity_changed(&mut self, x: i32, y: i32, z: i32, _entity: &dyn pc_world::block_entity::BlockEntity) {
        self.push(format!("tileEntityChanged {x} {y} {z}"));
    }

    fn level_event(&mut self, _source: Option<EntityId>, type_: i32, x: i32, y: i32, z: i32, data: i32) {
        self.push(format!("levelEvent {type_} {x} {y} {z} {data}"));
    }

    fn entity_added(&mut self, _entity: &dyn pc_world::entity::Entity) {
        self.push("entityAdded".to_owned());
    }

    fn entity_removed(&mut self, _entity: &dyn pc_world::entity::Entity) {
        self.push("entityRemoved".to_owned());
    }
}

fn layer(name: &str) -> LightLayer {
    match name {
        "sky" => LightLayer::Sky,
        "block" => LightLayer::Block,
        other => panic!("layer {other}"),
    }
}

fn int(t: &str) -> i32 {
    t.parse().unwrap_or_else(|_| panic!("not an int: {t}"))
}

/// Logs each light request as the Java reference prints it.
fn light_logger(log: Log) -> LightRequestHook {
    Box::new(move |layer, b| {
        let name = if layer == LightLayer::Sky { "sky" } else { "block" };
        log.lock().unwrap().push_back(format!("light {name} {} {} {} {} {} {}", b[0], b[1], b[2], b[3], b[4], b[5]));
    })
}

#[test]
fn level_matches_java() {
    let data = read_gz("world_level.txt.gz");
    let log: Log = Arc::default();
    let mut level = Level::new(LevelInfo::new(42, "ref"), DimensionKind::Normal);
    level.light_request_hook = Some(light_logger(log.clone()));
    let source = PlaceholderEntity::new(EntityId(1), 0.0, 0.0, 0.0);

    let mut m = Mismatches::default();
    let mut java_events: Vec<String> = Vec::new();
    let mut last_op = String::new();
    let mut last_result = (false, 0, 0, 0);
    let mut groups = 0;
    let mut skip_events = false;
    let mut skipped = 0;

    for line in data.lines() {
        let t: Vec<&str> = line.split(' ').collect();
        if t[0] == "ev" {
            java_events.push(t[1..].join(" "));
            continue;
        }
        // The events since the last line that was not one: Java's against Rust's.
        let rust_events: Vec<String> = log.lock().unwrap().drain(..).collect();
        if skip_events {
            skipped += 1;
            java_events.clear();
            skip_events = false;
        } else if !java_events.is_empty() || !rust_events.is_empty() {
            groups += 1;
            m.checked += 1;
            if java_events != rust_events {
                let first = java_events.iter().zip(&rust_events).position(|(a, b)| a != b);
                m.note(format!(
                    "events after `{last_op}`: java {} rust {}, first difference at {first:?}\n    java: {:?}\n    rust: {:?}",
                    java_events.len(),
                    rust_events.len(),
                    &java_events[..java_events.len().min(12)],
                    &rust_events[..rust_events.len().min(12)]
                ));
            }
            java_events.clear();
        }

        match t[0] {
            "skydarken" => level.sky_darken = int(t[1]),
            "section" => match t[1] {
                "build" => {
                    last_op = "build".to_owned();
                    for cx in -1..=1 {
                        for cz in -1..=1 {
                            level.insert_chunk(Box::new(LevelChunk::from_blocks(cx, cz, &terrain(cx, cz))));
                            level.recalc_heightmap(cx, cz);
                        }
                    }
                }
                "ops" => level.add_listener(Box::new(LogListener(log.clone()))),
                "after" => level.light_request_hook = None,
                "detached" => level.light_request_hook = Some(light_logger(log.clone())),
                other => panic!("section {other}"),
            },
            "detached" => {
                let (cx, cz) = (int(t[1]), int(t[2]));
                last_op = line.to_owned();
                let mut chunk = Box::new(LevelChunk::from_blocks(cx, cz, &terrain(cx, cz)));
                level.recalc_heightmap_detached(&mut chunk);
                level.insert_chunk(chunk);
            }
            "chunk" => {
                let (cx, cz) = (int(t[2]), int(t[3]));
                let chunk = level.get_chunk(cx, cz).expect("chunk");
                let flat = chunk.to_flat();
                let mut rust = vec![
                    s(chunk.min_height),
                    s(java_hash(&flat.blocks)),
                    s(java_hash(&flat.data)),
                    s(java_hash(&flat.sky_light)),
                    s(java_hash(&flat.block_light)),
                    s("h"),
                ];
                rust.extend(chunk.heightmap.iter().map(|&h| s(h)));
                m.whole(format!("chunk {} {cx} {cz}", t[1]), &t[4..], &rust);
            }
            "q" => {
                let (x, y, z) = (int(t[2]), int(t[3]), int(t[4]));
                let rust = [
                    s(level.get_tile(x, y, z)),
                    s(level.get_data(x, y, z)),
                    s(level.get_raw_brightness(x, y, z)),
                    b(level.is_sky_lit(x, y, z)),
                    b(level.can_see_sky(x, y, z)),
                    s(level.get_heightmap(x, z)),
                    s(level.get_top_solid_block(x, z)),
                    s(level.get_brightness_layer(LightLayer::Sky, x, y, z)),
                    s(level.get_brightness_layer(LightLayer::Block, x, y, z)),
                    s(level.get_light_color(x, y, z, 0)),
                    s(level.get_light_color(x, y, z, 7)),
                    f(LevelSource::get_brightness(&level, x, y, z)),
                    s(level.get_undarkened_raw_brightness(x, y, z)),
                ];
                m.whole(format!("q {} {x} {y} {z}", t[1]), &t[5..], &rust);
            }
            "cubes" => {
                let bb = parse_aabb(&t[2..8]);
                let cubes = level.get_cubes(&source, &bb);
                let mut rust = vec![s("n"), s(cubes.len())];
                for c in &cubes {
                    rust.push(s("|"));
                    rust.extend(aabb(c));
                }
                m.whole(format!("cubes {} {}", t[1], t[2..8].join(" ")), &t[8..], &rust);
            }
            "ray" => {
                let p = |i: usize| t[i].parse::<f64>().unwrap();
                let a = Vec3::new(p(2), p(3), p(4));
                let bv = Vec3::new(p(5), p(6), p(7));
                let h = level.clip(a, bv, t[8] == "1", t[9] == "1");
                m.whole(format!("ray {} {}", t[1], t[2..10].join(" ")), &t[10..], &hit(h));
            }
            "op" => {
                last_op = t[1..].join(" ");
                let a: Vec<i32> = t[2..].iter().filter_map(|v| v.parse().ok()).collect();
                skip_events = t[1] == "raw" && !level.has_chunk(a[0] >> 4, a[2] >> 4);
                let (pos, result) = match t[1] {
                    "settile" => ((a[0], a[1], a[2]), level.set_tile(a[0], a[1], a[2], a[3])),
                    "settiledata" => ((a[0], a[1], a[2]), level.set_tile_and_data(a[0], a[1], a[2], a[3], a[4])),
                    "setdata" => {
                        level.set_data(a[0], a[1], a[2], a[3]);
                        ((a[0], a[1], a[2]), true)
                    }
                    "settilenoupdate" => ((a[0], a[1], a[2]), level.set_tile_no_update(a[0], a[1], a[2], a[3])),
                    "settiledatanoupdate" => {
                        ((a[0], a[1], a[2]), level.set_tile_and_data_no_update(a[0], a[1], a[2], a[3], a[4]))
                    }
                    "setdatanoupdate" => ((a[0], a[1], a[2]), level.set_data_no_update(a[0], a[1], a[2], a[3])),
                    "raw" => ((a[0], a[1], a[2]), level.set_tile_and_data_raw(a[0], a[1], a[2], a[3], a[4])),
                    "brightness" => {
                        level.set_brightness_layer(layer(t[2]), a[0], a[1], a[2], a[3]);
                        ((a[0], a[1], a[2]), true)
                    }
                    "levelevent" => {
                        level.level_event(None, a[0], a[1], a[2], a[3], a[4]);
                        ((a[1], a[2], a[3]), true)
                    }
                    "tileevent" => {
                        level.tile_event(a[0], a[1], a[2], a[3], a[4]);
                        ((a[0], a[1], a[2]), true)
                    }
                    other => panic!("op {other}"),
                };
                last_result = (result, pos.0, pos.1, pos.2);
            }
            "result" => {
                let (result, x, y, z) = last_result;
                let has_te = (0..128).contains(&y) && level.get_tile_entity_mut(x, y, z).is_some();
                let rust = [
                    b(result),
                    s(level.get_tile(x, y, z)),
                    s(level.get_data(x, y, z)),
                    s(level.get_heightmap(x, z)),
                    s(level.get_brightness_layer(LightLayer::Sky, x, y, z)),
                    b(has_te),
                ];
                m.whole(format!("result of `{last_op}`"), &t[1..], &rust);
            }
            other => panic!("unknown key {other}"),
        }
    }
    assert!(groups > 100, "only {groups} groups of events were compared");
    eprintln!("level: {groups} groups of events compared, {skipped} raw edits of missing chunks left out");
    m.finish("level");
}
