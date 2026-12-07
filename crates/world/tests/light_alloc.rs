//! The light engine does not allocate in the steady state: once its queues have grown to what the edits need, a run of
//! [`Level::update_lights`] takes no memory. Counted with an allocator that counts this thread's allocations, so this
//! test has a binary of its own.

// The counter's initialiser is `const` already; this clippy misreads `thread_local!` with the global allocator.
#![allow(clippy::missing_const_for_thread_local)]

mod light_data;

use light_data::*;
use pc_world::level::Level;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct Counting;

thread_local! {
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}

fn count() {
    // `try_with`: the thread's counter may be gone while the thread shuts down.
    let _ = ALLOCATIONS.try_with(|n| n.set(n.get() + 1));
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count();
        unsafe { System.realloc(ptr, layout, new_size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn allocations() -> usize {
    ALLOCATIONS.with(|n| n.get())
}

/// One round of a dig: a 3 × 3 shaft from the surface down 12 blocks at one of four places, with a torch at its
/// foot, and last round's shaft filled back with stone.
fn dig(level: &mut Level, x0: i32, z0: i32, round: usize) {
    let spot = |r: usize| (x0 + (r % 4) as i32 * 6, z0 + (r % 4) as i32 * 3);
    if round > 0 {
        let (x, z) = spot(round - 1);
        for dx in 0..3 {
            for dz in 0..3 {
                for y in 50..66 {
                    if level.get_tile(x + dx, y, z + dz) == 0 || level.get_tile(x + dx, y, z + dz) == 50 {
                        level.set_tile_and_data_raw(x + dx, y, z + dz, 1, 0);
                    }
                }
            }
        }
    }
    let (x, z) = spot(round);
    for dx in 0..3 {
        for dz in 0..3 {
            for y in 54..66 {
                level.set_tile_and_data_raw(x + dx, y, z + dz, 0, 0);
            }
        }
    }
    level.set_tile_and_data_raw(x + 1, 54, z + 1, 50, 5);
}

#[test]
fn a_run_in_the_steady_state_does_not_allocate() {
    let before = allocations();
    std::hint::black_box(vec![0u8; 100]);
    assert!(allocations() > before, "the counting allocator counts nothing");

    let (scene, _) = Scene::open("light_overworld.bin.gz");
    let mut level = scene.level();
    for i in 0..scene.chunks.len() {
        level.insert_chunk(scene.chunk(i));
    }
    level.update_lights();
    let [kx0, kz0, ..] = scene.compared;
    let (x0, z0) = (kx0 * 16 + 4, kz0 * 16 + 4);

    // Two laps of the four places to warm up, then two laps counted.
    for round in 0..8 {
        dig(&mut level, x0, z0, round);
        level.update_lights();
    }
    for round in 8..16 {
        dig(&mut level, x0, z0, round);
        let before = allocations();
        level.update_lights();
        let stats = level.light_engine().stats;
        assert_eq!(allocations() - before, 0, "round {round} allocated ({stats:?})");
        assert!(stats.removed > 0 && stats.raised > 0, "round {round} did nothing: {stats:?}");
    }
}
