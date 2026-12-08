//! Times population, on the chunks `tools/java-ref/PopRef.java bench` times in the Java game, so the two can be
//! compared: the overworld of seed 42, the same 12 × 12 chunks made afresh each round, x-major, the light drained after
//! each chunk. It times the terrain (`getChunk`) and the population (`postProcess`) apart, as the Java bench does, and
//! prints the fastest round after the warm-up. Run it in release:
//!
//! ```sh
//! cargo run --release -p pc-worldgen --example population_bench
//! ```

use pc_core::JavaRandom;
use pc_world::dimension::DimensionKind;
use pc_world::level::{Level, LevelInfo};
use pc_world::light::LightMode;
use pc_worldgen::LevelGenerator;
use std::time::Instant;

const SEED: i64 = 42;
const SIDE: i32 = 12;
const ROUNDS: usize = 12;
const WARM_UP: usize = 4;

struct Round {
    chunks: usize,
    populated: usize,
    /// Microseconds a chunk.
    terrain: f64,
    populate: f64,
    all: f64,
}

/// One round: `ServerChunkCache.create`'s steps for each chunk, with the terrain and the population timed.
fn round(light: LightMode) -> Round {
    let mut level = Level::new(LevelInfo::new(SEED, "bench"), DimensionKind::Normal);
    level.set_light_mode(light);
    level.random = JavaRandom::new(SEED);
    let mut generator = LevelGenerator::new(&level.dimension, SEED);
    let (mut terrain, mut populate) = (0.0, 0.0);
    let start = Instant::now();
    for cx in 0..SIDE {
        for cz in 0..SIDE {
            let t = Instant::now();
            let chunk = generator.make_chunk(&mut level, cx, cz);
            terrain += t.elapsed().as_secs_f64();
            level.insert_chunk(chunk);
            level.get_chunk_mut(cx, cz).expect("in").light_lava();
            level.relight_faced_lights(cx, cz);
            level.load_chunk(cx, cz);
            let t = Instant::now();
            generator.populate_around(&mut level, cx, cz);
            populate += t.elapsed().as_secs_f64();
            while level.update_lights() {}
        }
    }
    let all = start.elapsed().as_secs_f64();
    let chunks = (SIDE * SIDE) as usize;
    let populated = (0..SIDE)
        .flat_map(|cx| (0..SIDE).map(move |cz| (cx, cz)))
        .filter(|&(cx, cz)| level.get_chunk(cx, cz).is_some_and(|c| c.terrain_populated))
        .count();
    Round {
        chunks,
        populated,
        terrain: terrain * 1e6 / chunks as f64,
        populate: populate * 1e6 / populated as f64,
        all: all * 1e6 / chunks as f64,
    }
}

fn main() {
    for (light, name) in [(LightMode::B173, "b1.7.3's light"), (LightMode::Engine, "the engine's light")] {
        println!("rust, one thread, {name}:");
        let mut best = (f64::MAX, f64::MAX, f64::MAX);
        for i in 0..ROUNDS {
            let r = round(light);
            println!(
                "round {i}: {} chunks, {} populated: getChunk {:.0} us/chunk, postProcess {:.0} us/chunk, all {:.0} us/chunk",
                r.chunks, r.populated, r.terrain, r.populate, r.all
            );
            if i >= WARM_UP {
                best = (best.0.min(r.terrain), best.1.min(r.populate), best.2.min(r.all));
            }
        }
        println!(
            "fastest after warm-up: getChunk {:.0} us/chunk, postProcess {:.0} us/chunk, all {:.0} us/chunk",
            best.0, best.1, best.2
        );
    }
}
