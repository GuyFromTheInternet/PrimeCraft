//! Times the light engine (WP08) on seed 4242's terrain, for comparison with `tools/java-ref/LightRef.java bench`.
//! Run it in release:
//!
//! ```sh
//! cargo run --release -p pc-worldgen --example light_bench [chunks-per-side] [b173]
//! ```
//!
//! - **New chunks**: a square of chunks lit on their own ([`light_chunk`]), on this thread and on rayon's pool.
//! - **The big dig** (RESEARCH.md section 2), as the Java bench does it: the chunks round the dig made x-major with the
//!   engine run after each, then a 49 × 21 × 49 cavern dug 40 to 20 blocks under the ground, 100 glowstone set in its
//!   roof, and the 49 × 18 × 49 blocks from the roof to 2 under the ground opened, each edit a `set_tile_no_update`.
//!   Each phase's edits are timed, then [`Level::update_lights`]. A first dig elsewhere warms the caches, as the Java
//!   bench's warms the JIT; then the dig runs [`RUNS`] times, each on a new level, and the medians are printed, as the
//!   Java bench prints them.
//!
//! Both chunk timings are repeated too: the square is lit [`RUNS`] times and the median printed.
//!
//! With `b173`, the dig runs with b1.7.3's light ([`LightMode::B173`], WP24, for exact runs) and each drain loops
//! until `update_lights` answers false, as LightRef's does; the new chunks are not timed, since that light lights none.

use pc_core::pos::ChunkPos;
use pc_world::chunk::LevelChunk;
use pc_world::dimension::{Dimension, DimensionKind};
use pc_world::ids::block as ids;
use pc_world::level::{Level, LevelInfo};
use pc_world::light::rules::{LightView, rule_value};
use pc_world::light::{ChunkLightScratch, LightLayer, LightMode, light_chunk};
use pc_worldgen::{ChunkGenerator, TerrainScratch, level_source_for, new_chunk_blocks};
use rayon::prelude::*;
use std::time::Instant;

const SEED: i64 = 4242;
/// Half the width of the dig.
const DIG_R: i32 = 24;
/// How many times each measurement runs.
const RUNS: usize = 7;

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

/// The level as the rule reads it.
struct View<'a>(&'a Level);

impl LightView for View<'_> {
    fn loaded(&self, x: i32, z: i32) -> bool {
        self.0.has_chunk(x >> 4, z >> 4)
    }
    fn tile(&self, x: i32, y: i32, z: i32) -> i32 {
        self.0.get_tile(x, y, z)
    }
    fn data(&self, x: i32, y: i32, z: i32) -> i32 {
        self.0.get_data(x, y, z)
    }
    fn light(&self, sky: bool, x: i32, y: i32, z: i32) -> i32 {
        self.0.get_brightness_layer(if sky { LightLayer::Sky } else { LightLayer::Block }, x, y, z)
    }
    fn sky_lit(&self, x: i32, y: i32, z: i32) -> bool {
        self.0.can_see_sky(x, y, z)
    }
}

/// Places in chunks `cx0..=cx1` by `cz0..=cz1` whose light is off LightUpdate's rule.
fn off_the_rule(level: &Level, sky: bool, cx0: i32, cz0: i32, cx1: i32, cz1: i32) -> usize {
    let view = View(level);
    let layer = if sky { LightLayer::Sky } else { LightLayer::Block };
    let mut n = 0;
    for x in cx0 * 16..cx1 * 16 + 16 {
        for z in cz0 * 16..cz1 * 16 + 16 {
            for y in 0..128 {
                n += (rule_value(&view, sky, x, y, z) != level.get_brightness_layer(layer, x, y, z)) as usize;
            }
        }
    }
    n
}

/// A chunk's terrain as a level chunk with its heightmap worked out, unlit.
fn terrain_chunk(generator: &ChunkGenerator, scratch: &mut TerrainScratch, cx: i32, cz: i32) -> LevelChunk {
    let mut blocks = new_chunk_blocks();
    generator.get_chunk(scratch, cx, cz, &mut blocks);
    let mut chunk = LevelChunk::from_blocks(cx, cz, &blocks[..]);
    chunk.recalc_heightmap_only();
    chunk
}

fn new_chunks(generator: &ChunkGenerator, side: i32) {
    let positions: Vec<ChunkPos> = (0..side * side).map(|i| ChunkPos::new(i % side, i / side)).collect();
    let mut scratch = TerrainScratch::new();
    let chunks: Vec<LevelChunk> = positions.iter().map(|p| terrain_chunk(generator, &mut scratch, p.x, p.z)).collect();
    let n = chunks.len() as f64;

    let copy_all = || -> Vec<LevelChunk> {
        chunks
            .iter()
            .map(|c| {
                let mut copy = LevelChunk::from_flat(c.x, c.z, &c.to_flat());
                copy.heightmap = c.heightmap;
                copy
            })
            .collect()
    };
    let (mut one, mut all) = (Vec::new(), Vec::new());
    for _ in 0..RUNS {
        let mut copies = copy_all();
        let mut light = ChunkLightScratch::new();
        let t = Instant::now();
        for chunk in &mut copies {
            light_chunk(chunk, false, &mut light);
        }
        one.push(ms(t) / n);
        let mut copies = copy_all();
        let t = Instant::now();
        copies.par_iter_mut().for_each_init(ChunkLightScratch::new, |light, chunk| light_chunk(chunk, false, light));
        all.push(ms(t) / n);
    }
    println!(
        "new chunks, lit alone (median of {RUNS}): {:.4} ms each on one thread, {:.4} ms each on {} threads ({} chunks)",
        median(one),
        median(all),
        rayon::current_num_threads(),
        chunks.len()
    );
}

/// Drains the light until `update_lights` answers false (once for the engine), answering how many calls it took.
fn drain(level: &mut Level) -> u32 {
    let mut calls = 1;
    while level.update_lights() {
        calls += 1;
    }
    calls
}

/// One dig on a new level; answers the ms per chunk of lighting and joining new chunks, then each phase's ms.
fn dig(generator: &ChunkGenerator, ox: i32, oz: i32, mode: LightMode, print: bool) -> [f64; 4] {
    let mut level = Level::new(LevelInfo::new(SEED, "bench"), DimensionKind::Normal);
    level.set_light_mode(mode);
    let (cx0, cz0) = ((ox - DIG_R - 32) >> 4, (oz - DIG_R - 32) >> 4);
    let (cx1, cz1) = ((ox + DIG_R + 32) >> 4, (oz + DIG_R + 32) >> 4);
    let mut scratch = TerrainScratch::new();
    let (mut light, mut made) = (0.0, 0);
    for cx in cx0..=cx1 {
        for cz in cz0..=cz1 {
            let mut blocks = new_chunk_blocks();
            generator.get_chunk(&mut scratch, cx, cz, &mut blocks);
            let mut chunk = LevelChunk::from_blocks(cx, cz, &blocks[..]);
            level.recalc_heightmap_detached(&mut chunk);
            level.insert_chunk(Box::new(chunk));
            let t = Instant::now();
            drain(&mut level);
            light += ms(t);
            made += 1;
        }
    }
    let oy = level.get_top_solid_block(ox, oz);
    let (rx0, rz0, rx1, rz1) = ((ox - DIG_R) >> 4, (oz - DIG_R) >> 4, (ox + DIG_R) >> 4, (oz + DIG_R) >> 4);
    if print {
        println!("dig at ({ox}, {oz}), ground at y {oy}");
        println!("  {made} chunks: lighting and joining each on the level's thread {:.3} ms", light / made as f64);
    }
    let fill = |level: &mut Level, y0: i32, y1: i32| {
        for x in ox - DIG_R..=ox + DIG_R {
            for z in oz - DIG_R..=oz + DIG_R {
                for y in y0..=y1 {
                    level.set_tile_no_update(x, y, z, 0);
                }
            }
        }
    };
    let mut times = [light / made as f64, 0.0, 0.0, 0.0];
    type Edit<'a> = Box<dyn Fn(&mut Level) + 'a>;
    let phases: [(&str, Edit); 3] = [
        ("cavern", Box::new(|level: &mut Level| fill(level, oy - 40, oy - 20))),
        (
            "glowstone",
            Box::new(|level: &mut Level| {
                for i in 0..100 {
                    level.set_tile_no_update(
                        ox + (i * 7) % 49 - DIG_R,
                        oy - 19,
                        oz + (i * 31) % 49 - DIG_R,
                        ids::LIGHT_GEM,
                    );
                }
            }),
        ),
        ("opened", Box::new(|level: &mut Level| fill(level, oy - 19, oy - 2))),
    ];
    for (k, (name, edit)) in phases.into_iter().enumerate() {
        let t = Instant::now();
        edit(&mut level);
        let edits = ms(t);
        let pending = level.get_pending_light_updates();
        let t = Instant::now();
        let calls = drain(&mut level);
        let run = ms(t);
        times[k + 1] = run;
        let stats = level.light_engine().stats;
        if print {
            println!(
                "  {name:<9} edits {edits:8.2} ms, {pending:7} boxes queued, update_lights {run:7.2} ms in {calls} calls ({} checked, {} \
                 removed, {} raised); then off the rule: sky {}, block {}",
                stats.checked,
                stats.removed,
                stats.raised,
                off_the_rule(&level, true, rx0 - 1, rz0 - 1, rx1 + 1, rz1 + 1),
                off_the_rule(&level, false, rx0 - 1, rz0 - 1, rx1 + 1, rz1 + 1),
            );
        }
    }
    times
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = if args.iter().any(|a| a == "b173") { LightMode::B173 } else { LightMode::Engine };
    let side: i32 = args.iter().find(|a| *a != "b173").map_or(32, |s| s.parse().expect("chunks per side"));
    let generator = level_source_for(&Dimension::new(DimensionKind::Normal, SEED), SEED);
    println!("rust, seed {SEED}, unpopulated terrain, light {mode:?}");
    if mode == LightMode::Engine {
        new_chunks(&generator, side);
    }
    dig(&generator, 2000, 2000, mode, false);
    let runs: Vec<[f64; 4]> = (0..RUNS).map(|i| dig(&generator, 3000, 3000, mode, i == 0)).collect();
    let m = |k: usize| median(runs.iter().map(|r| r[k]).collect());
    println!(
        "medians of {RUNS} digs: new chunks {:.3} ms each; update_lights cavern {:.2} ms, glowstone {:.2} ms, opened \
         {:.2} ms, all three {:.2} ms",
        m(0),
        m(1),
        m(2),
        m(3),
        median(runs.iter().map(|r| r[1] + r[2] + r[3]).collect())
    );
}
