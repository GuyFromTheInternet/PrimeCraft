//! The big dig (RESEARCH.md section 2) through b1.7.3's light ([`LightMode::B173`], WP24), against b1.7.3's own
//! light after each phase. It lives here because it needs the terrain.
//!
//! Regenerate the data with (see tools/java-ref/LightRef.java, `digData`):
//!
//! ```sh
//! "C:/Program Files/Java/jdk-25/bin/java.exe" -cp D:/Downoloads/MinecraftMod/minecraft/bin \
//!   tools/java-ref/LightRef.java dig crates/worldgen/tests/data
//! ```
//!
//! The scene is `light_bench`'s and LightRef's: seed 4242, unpopulated terrain, the 8 × 8 chunks round (3000, 3000)
//! made x-major with the light drained after each, then a 49 × 21 × 49 cavern dug 40 to 20 blocks under the ground,
//! 100 glowstone set in its roof, and the 49 × 18 × 49 blocks from the roof to 2 under the ground opened, each edit a
//! `set_tile_no_update` and each phase followed by draining the light until `update_lights` answers false.
//!
//! Everything is the port's from the terrain on: `recalcHeightmap` on each new chunk before it comes in, its light
//! requests, the drains. The file holds, as each chunk is made, the boxes queued and the calls the drain took; after
//! each phase the same, then each chunk's hashes of its heightmap, sky light and block light, then every place in the
//! dug chunks and the ring round them that is off `LightUpdate`'s rule. Each line of ours must equal b1.7.3's. That
//! includes the 74 places b1.7.3 leaves off the rule: the dark lava in the terrain (67 block values) and 7 sky values
//! the column rule left.

use flate2::read::GzDecoder;
use pc_world::block::blocks;
use pc_world::chunk::LevelChunk;
use pc_world::dimension::{Dimension, DimensionKind};
use pc_world::ids::block as ids;
use pc_world::level::{Level, LevelInfo};
use pc_world::light::{LightLayer, LightMode};
use pc_worldgen::{TerrainScratch, level_source_for, new_chunk_blocks};
use std::io::Read;

const DATA: &[u8] = include_bytes!("data/light_dig_b173.txt.gz");
const SEED: i64 = 4242;
const OX: i32 = 3000;
const OZ: i32 = 3000;
/// Half the width of the dig.
const DIG_R: i32 = 24;

fn fnv(bytes: &[u8]) -> i64 {
    let mut h = 0xcbf29ce484222325u64;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h as i64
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

/// LightRef's `rule`: `LightUpdate`'s rule at one place, read through the level as b1.7.3 read it (a neighbour above
/// or below the world reads as the place itself).
fn rule(level: &Level, layer: LightLayer, x: i32, y: i32, z: i32) -> i32 {
    let r = blocks();
    let tile = level.get_tile(x, y, z) as usize;
    let block = r.light_block[tile].max(1);
    let emit = match layer {
        LightLayer::Sky => {
            if level.is_sky_lit(x, y, z) {
                15
            } else {
                0
            }
        }
        LightLayer::Block => {
            if r.faced_light[tile] {
                0
            } else {
                r.light_emission[tile]
            }
        }
    };
    if block >= 15 && emit == 0 {
        return 0;
    }
    let mut target = 0;
    for (dx, dy, dz, face) in [(-1, 0, 0, 5), (1, 0, 0, 4), (0, -1, 0, 1), (0, 1, 0, 0), (0, 0, -1, 3), (0, 0, 1, 2)] {
        let (nx, ny, nz) = (x + dx, y + dy, z + dz);
        let mut light = level.get_brightness_layer(layer, nx, ny, nz);
        if layer == LightLayer::Block && light < 15 {
            let t = level.get_tile(nx, ny, nz);
            if r.faced_light[t as usize] {
                light = light.max(r.get(t).map_or(0, |b| b.get_glow(level, nx, ny, nz, face)));
            }
        }
        target = target.max(light);
    }
    (target - block).max(0).max(emit)
}

/// LightRef's `digPhase`: the phase line, each chunk's hashes, and the places in the ring off the rule.
fn phase(
    level: &Level,
    out: &mut Vec<String>,
    name: &str,
    pending: usize,
    calls: i32,
    chunks: [i32; 4],
    ring: [i32; 4],
) {
    out.push(format!("phase {name} {pending} {calls}"));
    for cx in chunks[0]..=chunks[2] {
        for cz in chunks[1]..=chunks[3] {
            let chunk = level.get_chunk(cx, cz).expect("made");
            let flat = chunk.to_flat();
            out.push(format!(
                "chunk {cx} {cz} {} {} {}",
                fnv(&chunk.heightmap),
                fnv(&flat.sky_light),
                fnv(&flat.block_light)
            ));
        }
    }
    for x in ring[0] * 16..ring[2] * 16 + 16 {
        for z in ring[1] * 16..ring[3] * 16 + 16 {
            for y in 0..128 {
                for (layer, word) in [(LightLayer::Sky, "sky"), (LightLayer::Block, "block")] {
                    let light = level.get_brightness_layer(layer, x, y, z);
                    let rule = rule(level, layer, x, y, z);
                    if light != rule {
                        out.push(format!("off {word} {x} {y} {z} {light} {rule}"));
                    }
                }
            }
        }
    }
}

fn fill(level: &mut Level, y0: i32, y1: i32) {
    for x in OX - DIG_R..=OX + DIG_R {
        for z in OZ - DIG_R..=OZ + DIG_R {
            for y in y0..=y1 {
                level.set_tile_no_update(x, y, z, 0);
            }
        }
    }
}

#[test]
fn the_big_dig_leaves_b173s_light() {
    let mut text = String::new();
    GzDecoder::new(DATA).read_to_string(&mut text).expect("gzip");
    let java: Vec<&str> = text.lines().collect();

    let chunks = [(OX - DIG_R - 32) >> 4, (OZ - DIG_R - 32) >> 4, (OX + DIG_R + 32) >> 4, (OZ + DIG_R + 32) >> 4];
    let ring = [((OX - DIG_R) >> 4) - 1, ((OZ - DIG_R) >> 4) - 1, ((OX + DIG_R) >> 4) + 1, ((OZ + DIG_R) >> 4) + 1];
    let mut ours = vec![
        format!("chunks {} {} {} {}", chunks[0], chunks[1], chunks[2], chunks[3]),
        format!("ring {} {} {} {}", ring[0], ring[1], ring[2], ring[3]),
    ];

    // The chunks, made as LightRef's GenSource.create makes them unpopulated: the terrain, `recalcHeightmap` before
    // the chunk is in the level, then in, `lightLava` (empty) and `relightFacedLights`, then the drain.
    let generator = level_source_for(&Dimension::new(DimensionKind::Normal, SEED), SEED);
    let mut level = Level::new(LevelInfo::new(SEED, "dig"), DimensionKind::Normal);
    level.set_light_mode(LightMode::B173);
    let mut scratch = TerrainScratch::new();
    for cx in chunks[0]..=chunks[2] {
        for cz in chunks[1]..=chunks[3] {
            let mut blocks = new_chunk_blocks();
            generator.get_chunk(&mut scratch, cx, cz, &mut blocks);
            let mut chunk = LevelChunk::from_blocks(cx, cz, &blocks[..]);
            level.recalc_heightmap_detached(&mut chunk);
            level.insert_chunk(Box::new(chunk));
            level.relight_faced_lights(cx, cz);
            let pending = level.get_pending_light_updates();
            let calls = drain(&mut level);
            ours.push(format!("new {cx} {cz} {pending} {calls}"));
        }
    }
    let oy = level.get_top_solid_block(OX, OZ);
    ours.push(format!("ground {oy}"));
    phase(&level, &mut ours, "made", 0, 0, chunks, ring);

    fill(&mut level, oy - 40, oy - 20);
    let pending = level.get_pending_light_updates();
    let calls = drain(&mut level);
    phase(&level, &mut ours, "cavern", pending, calls, chunks, ring);

    for i in 0..100 {
        level.set_tile_no_update(OX + (i * 7) % 49 - DIG_R, oy - 19, OZ + (i * 31) % 49 - DIG_R, ids::LIGHT_GEM);
    }
    let pending = level.get_pending_light_updates();
    let calls = drain(&mut level);
    phase(&level, &mut ours, "glowstone", pending, calls, chunks, ring);

    fill(&mut level, oy - 19, oy - 2);
    let pending = level.get_pending_light_updates();
    let calls = drain(&mut level);
    phase(&level, &mut ours, "opened", pending, calls, chunks, ring);

    let differing: Vec<String> = (0..ours.len().max(java.len()))
        .filter(|&i| ours.get(i).map(String::as_str) != java.get(i).copied())
        .take(12)
        .map(|i| format!("line {}: ours {:?}, b1.7.3 {:?}", i + 1, ours.get(i), java.get(i)))
        .collect();
    assert!(differing.is_empty(), "the dig's light differs from b1.7.3's:\n{}", differing.join("\n"));

    // The places b1.7.3 leaves off the rule, once the dig is opened.
    let opened = ours.iter().position(|l| l.starts_with("phase opened")).expect("phase");
    let off = |word: &str| ours[opened..].iter().filter(|l| l.starts_with(&format!("off {word} "))).count();
    assert_eq!((off("sky"), off("block")), (7, 67));
    let drained: Vec<&String> = ours.iter().filter(|l| l.starts_with("phase")).collect();
    eprintln!("{} lines equal to b1.7.3's, phases {drained:?}", ours.len());
}
