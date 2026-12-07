//! Times terrain generation, on the chunks `tools/java-ref/TerrainRef.java bench` times in the Java game, so the two
//! can be compared. Run it in release:
//!
//! ```sh
//! cargo run --release -p pc-worldgen --example terrain_bench [chunks-per-side]
//! ```

use pc_core::pos::ChunkPos;
use pc_world::dimension::{Dimension, DimensionKind};
use pc_worldgen::{ChunkGenerator, TerrainScratch, level_source_for, new_chunk_blocks};
use std::time::Instant;

const SEED: i64 = 1234567890123;

/// Chunks (`x`, `z`) of a `side` × `side` square from (0, 0), in the Java bench's order.
fn square(side: i32) -> Vec<ChunkPos> {
    (0..side * side).map(|i| ChunkPos::new(i % side, i / side)).collect()
}

/// Generates `chunks` one after another on this thread, and returns the seconds it took and a checksum.
fn serial(generator: &ChunkGenerator, scratch: &mut TerrainScratch, chunks: &[ChunkPos]) -> (f64, u64) {
    let mut blocks = new_chunk_blocks();
    let mut sink = 0u64;
    let start = Instant::now();
    for pos in chunks {
        generator.get_chunk(scratch, pos.x, pos.z, &mut blocks);
        sink += blocks[64] as u64;
    }
    (start.elapsed().as_secs_f64(), sink)
}

fn main() {
    let side: i32 = std::env::args().nth(1).map_or(32, |s| s.parse().expect("chunks per side"));
    let chunks = square(side);
    let n = chunks.len() as f64;
    let threads = rayon::current_num_threads();
    println!("rust, {threads} threads in rayon's pool, {} chunks per run, seed {SEED}", chunks.len());

    let normal = level_source_for(&Dimension::new(DimensionKind::Normal, SEED), SEED);
    let mut scratch = TerrainScratch::new();
    let warm: Vec<ChunkPos> = (0..2000).map(|i| ChunkPos::new(5000 + i % 50, -5000 - i / 50)).collect();
    let mut sink = serial(&normal, &mut scratch, &warm).1;
    for _ in 0..3 {
        let (secs, s) = serial(&normal, &mut scratch, &chunks);
        sink += s;
        println!("normal, one thread: terrain {:.3} ms/chunk ({:.0} chunks/s)", secs * 1e3 / n, n / secs);
    }

    let hell = level_source_for(&Dimension::new(DimensionKind::Hell, SEED), SEED);
    let warm: Vec<ChunkPos> = (0..1000).map(|i| ChunkPos::new(5000 + i % 50, -5000 - i / 50)).collect();
    sink += serial(&hell, &mut scratch, &warm).1;
    let (secs, s) = serial(&hell, &mut scratch, &chunks);
    sink += s;
    println!("hell, one thread: terrain {:.3} ms/chunk ({:.0} chunks/s)", secs * 1e3 / n, n / secs);

    let warm: Vec<ChunkPos> = (0..threads as i32 * 400).map(|i| ChunkPos::new(9000 + i % 20, i / 20)).collect();
    sink += normal.generate_parallel(&warm).iter().map(|b| b[64] as u64).sum::<u64>();
    for _ in 0..3 {
        let start = Instant::now();
        let out = normal.generate_parallel(&chunks);
        let secs = start.elapsed().as_secs_f64();
        sink += out.iter().map(|b| b[64] as u64).sum::<u64>();
        println!("normal, {threads} threads (one shared generator): terrain {:.0} chunks/s", n / secs);
    }
    for _ in 0..3 {
        let start = Instant::now();
        let generator = level_source_for(&Dimension::new(DimensionKind::Normal, SEED), SEED);
        let out = generator.generate_parallel(&chunks);
        let secs = start.elapsed().as_secs_f64();
        sink += out.iter().map(|b| b[64] as u64).sum::<u64>();
        println!("normal, {threads} threads (generator made inside the timing): terrain {:.0} chunks/s", n / secs);
    }
    println!("(sink {sink})");
}
