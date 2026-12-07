//! What saving costs the tick thread, with the IO thread and without it (`IoMode::Inline`, b1.7.3's way). Ignored by
//! default; run in release:
//!
//! ```sh
//! cargo test --release -p pc-storage --test io_bench -- --ignored --nocapture
//! ```
//!
//! A 21 × 21 square of chunks (one player's view), made from the checked-in world's chunks, is saved as the server's
//! chunk cache saves: batches of 24 (an autosave, `save(false)`), then all of them (`save(true)`, on stopping). Each
//! save call is timed on the calling thread, which is the tick thread's cost; the IO thread's own time is the wait in
//! `flush`. A load is timed the same way, chunk by chunk.

mod common;

use common::*;
use pc_storage::chunk::{decode_chunk, finish_load};
use pc_storage::{IoMode, LevelStorage, McRegionLevelStorage};
use pc_world::chunk::LevelChunk;
use pc_world::dimension::DimensionKind;
use pc_world::level::{Level, LevelInfo};
use std::time::{Duration, Instant};

fn percentile(times: &mut [Duration], p: f64) -> f64 {
    times.sort();
    times[((times.len() - 1) as f64 * p) as usize].as_secs_f64() * 1e6
}

#[test]
#[ignore]
fn tick_time_while_saving() {
    let base = world_copy("mcregion", "io-bench-source");
    let sources: Vec<Vec<u8>> =
        region_chunks(&base.join("mcregion/region")).into_iter().map(|(_, _, _, bytes)| bytes).collect();
    for mode in [IoMode::Inline, IoMode::Thread] {
        let dir = scratch(&format!("io-bench-{mode:?}"));
        let mut storage = McRegionLevelStorage::with_mode(&dir, "w", false, mode).unwrap();
        let mut chunks = storage.create_chunk_storage(&DimensionKind::Normal).unwrap();
        let mut level = Level::new(LevelInfo::new(42, "bench"), DimensionKind::Normal);
        let mut square: Vec<Box<LevelChunk>> = Vec::new();
        for i in 0..441 {
            let (x, z) = (i % 21 - 10, i / 21 - 10);
            let (_, root) = pc_nbt::read(&sources[i as usize % sources.len()]).unwrap();
            square.push(finish_load(&mut level, decode_chunk(&root, x, z).unwrap().unwrap()));
        }
        let mut save_times = Vec::new();
        let mut batch_times = Vec::new();
        let start = Instant::now();
        for batch in square.chunks_mut(24) {
            let t = Instant::now();
            for chunk in batch {
                let t = Instant::now();
                chunks.save(&level, chunk).unwrap();
                save_times.push(t.elapsed());
            }
            batch_times.push(t.elapsed());
        }
        let queued = start.elapsed();
        chunks.flush();
        let all_written = start.elapsed();
        let t = Instant::now();
        for chunk in square.iter_mut() {
            chunks.save(&level, chunk).unwrap();
        }
        let forced_call = t.elapsed();
        chunks.flush();
        let forced_all = t.elapsed();
        let mut load_times = Vec::new();
        for i in 0..441 {
            let t = Instant::now();
            let chunk = chunks.load(&mut level, i % 21 - 10, i / 21 - 10).unwrap().unwrap();
            load_times.push(t.elapsed());
            std::hint::black_box(chunk);
        }
        eprintln!("{mode:?}:");
        eprintln!(
            "  save, one chunk on the tick thread: median {:.1} us, 99th {:.1} us, max {:.1} us",
            percentile(&mut save_times, 0.5),
            percentile(&mut save_times, 0.99),
            percentile(&mut save_times, 1.0)
        );
        eprintln!(
            "  autosave batch of 24 on the tick thread: median {:.2} ms, max {:.2} ms",
            percentile(&mut batch_times, 0.5) / 1e3,
            percentile(&mut batch_times, 1.0) / 1e3
        );
        eprintln!(
            "  441 chunks in batches: {:.1} ms on the tick thread, {:.1} ms until written",
            queued.as_secs_f64() * 1e3,
            all_written.as_secs_f64() * 1e3
        );
        eprintln!(
            "  forced save of 441: {:.1} ms on the tick thread, {:.1} ms with the flush",
            forced_call.as_secs_f64() * 1e3,
            forced_all.as_secs_f64() * 1e3
        );
        eprintln!(
            "  load, one chunk (waits for the read): median {:.1} us, 99th {:.1} us",
            percentile(&mut load_times, 0.5),
            percentile(&mut load_times, 0.99)
        );
        storage.flush();
    }
}
