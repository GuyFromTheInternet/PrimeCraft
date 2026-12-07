//! Benchmark of entity ticks: mobs wandering, colliding and pushing each other on the entity tests' terrain, timed per
//! entity tick, with the allocations counted.
//!
//! ```sh
//! cargo bench -p pc-world --bench entity_tick [-- <mobs> <ticks>]
//! ```
//!
//! The Java game's number comes from `tools/java-ref/EntityRef.java bench <mobs> <ticks>`, which does the same: the
//! same terrain, the same mobs at the same places (eight kinds in turn, dropped from y 70 at places from
//! `Random(1)`), `<ticks>` ticks to warm up (the JIT compiles the tick), then `<ticks>` ticks timed. The time per
//! entity tick is the timed ticks' time over the entities ticked. Both run in an exact run, so both draw the same
//! randoms and do the same work.

#[path = "../tests/common/entity_terrain.rs"]
mod entity_terrain;

use pc_core::{JavaRandom, randoms};
use pc_world::entity::Entity;
use pc_world::entity::animal::{Chicken, Cow, Pig, Sheep};
use pc_world::entity::monster::{Creeper, Skeleton, Spider, Zombie};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

/// Counts allocations, to show a tick makes none per entity.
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

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        // SAFETY: `ptr` came from `System.alloc` with this layout; the caller's new size, passed on unchanged.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

fn main() {
    let args: Vec<usize> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    let mobs = args.first().copied().unwrap_or(1000);
    let ticks = args.get(1).copied().unwrap_or(200);

    randoms::set_exact(true);
    let mut level = entity_terrain::build_level();
    randoms::set_exact(true);
    let mut r = JavaRandom::new(1);
    for i in 0..mobs {
        let x = (r.next_int_bounded(40) - 20) as f64 + 0.5;
        let z = (r.next_int_bounded(40) - 20) as f64 + 0.5;
        let mut e: Box<dyn Entity> = match i % 8 {
            0 => Box::new(Zombie::new(&level)),
            1 => Box::new(Skeleton::new(&level)),
            2 => Box::new(Creeper::new(&level)),
            3 => Box::new(Spider::new(&level)),
            4 => Box::new(Pig::new(&level)),
            5 => Box::new(Sheep::new(&level)),
            6 => Box::new(Cow::new(&level)),
            _ => Box::new(Chicken::new(&level)),
        };
        e.base_mut().move_to(x, 70.0, z, 0.0, 0.0);
        level.add_entity(e);
    }

    for _ in 0..ticks {
        level.tick_entities();
    }
    let mut count = 0usize;
    let allocations = ALLOCATIONS.load(Ordering::Relaxed);
    let start = Instant::now();
    for _ in 0..ticks {
        count += level.entities.order.len();
        level.tick_entities();
    }
    let ns = start.elapsed().as_nanos() as f64;
    let allocations = ALLOCATIONS.load(Ordering::Relaxed) - allocations;
    // The places summed in list order: the same number from both games shows they did the same work.
    let places: f64 = level
        .entities
        .order
        .iter()
        .filter_map(|&id| level.entities.get(id))
        .map(|e| e.base().x + e.base().y + e.base().z)
        .sum();
    println!(
        "rust {} entities, {ticks} ticks: {:.1} ns per entity tick, {:.4} allocations per entity tick, places {places:?}",
        level.entities.order.len(),
        ns / count as f64,
        allocations as f64 / count as f64
    );
}
