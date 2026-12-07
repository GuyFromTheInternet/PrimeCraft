//! Micro-benchmark of `pc_core::java::{sin, cos}` (HotSpot's stubs, ported) against `f64::sin` and `f64::cos` (the
//! platform's C library), per call, with the allocations each loop makes counted.
//!
//! ```sh
//! cargo bench -p pc-core --bench java_math
//! ```
//!
//! Each input set holds 4096 doubles from fixed seeds. The loops sum the results, so each call is independent of the
//! one before and the figures are throughput, as in a loop over entities or tree branches.

use pc_core::JavaRandom;
use pc_core::java;
use std::alloc::{GlobalAlloc, Layout, System};
use std::f64::consts::PI;
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

/// Counts allocations, to show the functions make none.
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

const N: usize = 4096;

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

/// Times `f` over `xs`, summing the results.
fn per_call(name: &str, xs: &[f64], f: impl Fn(f64) -> f64) {
    measure(name, xs.len(), || {
        let mut sum = 0.0;
        for &x in xs {
            sum += f(black_box(x));
        }
        black_box(sum);
    });
}

fn inputs(seed: i64, f: impl Fn(&mut JavaRandom) -> f64) -> Vec<f64> {
    let mut r = JavaRandom::new(seed);
    (0..N).map(|_| f(&mut r)).collect()
}

fn main() {
    let sets = [
        ("float yaw * PI / 180", inputs(1, |r| (r.next_float() * 720.0 - 360.0) as f64 * PI / 180.0)),
        ("uniform in +-2pi", inputs(2, |r| (r.next_double() * 4.0 - 2.0) * PI)),
        ("uniform in +-90112 (main path's end)", inputs(3, |r| (r.next_double() * 2.0 - 1.0) * 90112.0)),
        (
            "huge, 2^16 to 2^1024 (Payne-Hanek)",
            inputs(4, |r| {
                let fraction = r.next_long() as u64 & 0x800F_FFFF_FFFF_FFFF;
                f64::from_bits(fraction | ((0x40F + r.next_int_bounded(0x7FF - 0x40F)) as u64) << 52)
            }),
        ),
    ];
    println!("pc-core java::sin and java::cos against the platform's, {N} inputs per set");
    for (set, xs) in &sets {
        println!("{set}");
        // Function items, not pointers, so each call is inlined where it can be, as in game code.
        per_call("  java::sin", xs, java::sin);
        per_call("  f64::sin", xs, f64::sin);
        per_call("  java::cos", xs, java::cos);
        per_call("  f64::cos", xs, f64::cos);
    }
}
