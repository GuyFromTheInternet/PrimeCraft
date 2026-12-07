//! Micro-benchmark of the level's block access: `get_tile`, `get_data` and `set_tile`, cached and uncached, with the
//! allocations each loop makes counted.
//!
//! ```sh
//! cargo bench -p pc-world --bench level_access
//! ```
//!
//! The level is 16 × 16 chunks of stone to y 63 with air above. "Scan" reads every block of one chunk in turn, so
//! the chunk map's last-hit cache always hits; "random" reads places spread over all 256 chunks, so most lookups miss
//! the cache and hash; "neighbours" reads a place and its six neighbours, as block updates and light do.

use pc_core::JavaRandom;
use pc_world::chunk::LevelChunk;
use pc_world::dimension::DimensionKind;
use pc_world::level::{Level, LevelInfo};
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

/// Counts allocations, to show the access paths make none.
struct Counting;

static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every call goes straight to the system allocator with the caller's arguments; the counter is atomic.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        // SAFETY: the caller's layout, passed on unchanged.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: `ptr` came from `System.alloc` with this layout.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

const SIDE: i32 = 16;

fn build() -> Level {
    let mut level = Level::new(LevelInfo::new(1, "bench"), DimensionKind::Normal);
    let mut blocks = vec![0u8; 32768];
    for xz in 0..256 {
        for y in 0..64 {
            blocks[xz << 7 | y] = 1;
        }
    }
    for cx in 0..SIDE {
        for cz in 0..SIDE {
            level.insert_chunk(Box::new(LevelChunk::from_blocks(cx, cz, &blocks)));
            level.recalc_heightmap(cx, cz);
        }
    }
    level
}

/// Runs `body` (which does `ops` operations) until about 0.2 s have gone, five times, and prints the best and the
/// median nanoseconds per operation, with the allocations per run.
fn measure(name: &str, ops: usize, mut body: impl FnMut()) {
    body();
    let mut runs = Vec::new();
    let mut allocations = 0;
    for _ in 0..5 {
        let before = ALLOCATIONS.load(Ordering::Relaxed);
        let start = Instant::now();
        let mut n = 0;
        while start.elapsed().as_secs_f64() < 0.2 {
            body();
            n += 1;
        }
        let elapsed = start.elapsed().as_secs_f64();
        allocations = (ALLOCATIONS.load(Ordering::Relaxed) - before) / n;
        runs.push(elapsed * 1e9 / (n * ops) as f64);
    }
    runs.sort_by(f64::total_cmp);
    println!("{name:<44} {:>7.2} ns/op best {:>7.2} median   {allocations} allocations per run", runs[0], runs[2]);
}

fn main() {
    let mut level = build();
    let mut random = JavaRandom::new(42);
    let places: Vec<(i32, i32, i32)> = (0..1 << 16)
        .map(|_| (random.next_int_bounded(SIDE * 16), random.next_int_bounded(128), random.next_int_bounded(SIDE * 16)))
        .collect();
    let deep: Vec<(i32, i32, i32)> =
        places.iter().map(|&(x, y, z)| (x.clamp(1, SIDE * 16 - 2), 1 + y % 60, z.clamp(1, SIDE * 16 - 2))).collect();

    println!("pc-world level access, {} chunks", SIDE * SIDE);
    measure("get_tile, scan of one chunk (cache hits)", 32768, || {
        let mut sum = 0;
        for x in 32..48 {
            for z in 32..48 {
                for y in 0..128 {
                    sum += level.get_tile(x, y, z);
                }
            }
        }
        black_box(sum);
    });
    measure("get_data, scan of one chunk", 32768, || {
        let mut sum = 0;
        for x in 32..48 {
            for z in 32..48 {
                for y in 0..128 {
                    sum += level.get_data(x, y, z);
                }
            }
        }
        black_box(sum);
    });
    measure("get_tile, random over 256 chunks", places.len(), || {
        let mut sum = 0;
        for &(x, y, z) in &places {
            sum += level.get_tile(x, y, z);
        }
        black_box(sum);
    });
    measure("get_data, random over 256 chunks", places.len(), || {
        let mut sum = 0;
        for &(x, y, z) in &places {
            sum += level.get_data(x, y, z);
        }
        black_box(sum);
    });
    measure("get_tile, a place and its 6 neighbours", places.len() * 7, || {
        let mut sum = 0;
        for &(x, y, z) in &deep {
            sum += level.get_tile(x, y, z)
                + level.get_tile(x - 1, y, z)
                + level.get_tile(x + 1, y, z)
                + level.get_tile(x, y - 1, z)
                + level.get_tile(x, y + 1, z)
                + level.get_tile(x, y, z - 1)
                + level.get_tile(x, y, z + 1);
        }
        black_box(sum);
    });
    let mut flip = false;
    measure("set_tile underground, with neighbour updates", deep.len(), || {
        flip = !flip;
        let tile = if flip { 4 } else { 1 };
        for &(x, y, z) in &deep {
            black_box(level.set_tile(x, y, z, tile));
        }
    });
    measure("set_tile_no_update underground", deep.len(), || {
        flip = !flip;
        let tile = if flip { 4 } else { 1 };
        for &(x, y, z) in &deep {
            black_box(level.set_tile_no_update(x, y, z, tile));
        }
    });
    measure("set_tile_and_data_raw underground", deep.len(), || {
        flip = !flip;
        for &(x, y, z) in &deep {
            black_box(level.set_tile_and_data_raw(x, y, z, 35, flip as i32));
        }
    });
    let surface: Vec<(i32, i32, i32)> = deep.iter().map(|&(x, _, z)| (x, 64, z)).collect();
    measure("set_tile on the surface (heightmap moves)", surface.len(), || {
        flip = !flip;
        let tile = if flip { 1 } else { 0 };
        for &(x, y, z) in &surface {
            black_box(level.set_tile(x, y, z, tile));
        }
    });
}
