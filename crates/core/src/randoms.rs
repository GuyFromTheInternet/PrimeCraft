//! `util.Randoms`: where the game gets randomness that vanilla seeded from the clock (the level's random and its
//! random ticks, each entity's random, explosions, items' shared randoms).
//!
//! Normally that is still the clock. In an exact run (the harness's `--exact`, or `PRIMECRAFT_EXACT=1`) each is seeded
//! from what it is instead, so two runs of the same script from the same world seed compute the same world, and an
//! optimisation can be checked by hashing the world on two builds. Call [`set_exact`] once at start-up, before any
//! world exists; after that the switch never changes.

use crate::java::{JavaRandom, ushr_long};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};

static EXACT: AtomicBool = AtomicBool::new(false);
static COUNTER: AtomicI64 = AtomicI64::new(0);
/// The one generator behind [`random`]: seeded in exact runs, from the clock otherwise.
static SHARED: Mutex<Option<JavaRandom>> = Mutex::new(None);

/// Turns exact runs on or off. Call once, at start-up.
pub fn set_exact(exact: bool) {
    EXACT.store(exact, Ordering::Relaxed);
    COUNTER.store(0, Ordering::Relaxed);
    *SHARED.lock().unwrap_or_else(|e| e.into_inner()) = exact.then(|| JavaRandom::new(mix(0x004D_4154_4852)));
}

/// Whether this is an exact run.
#[inline]
pub fn is_exact() -> bool {
    EXACT.load(Ordering::Relaxed)
}

/// A random seeded from the clock, or in exact runs from `salt`.
pub fn create(salt: i64) -> JavaRandom {
    if is_exact() { JavaRandom::new(mix(salt)) } else { JavaRandom::from_entropy() }
}

/// As [`create`], for things made one after another, such as explosions: in exact runs each is seeded from its kind
/// and its place in that order.
pub fn next(kind: i64) -> JavaRandom {
    if is_exact() {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        JavaRandom::new(mix((kind << 40) ^ n))
    } else {
        JavaRandom::from_entropy()
    }
}

/// A random int from the clock, or in exact runs from `salt`.
pub fn next_int(salt: i64) -> i32 {
    if is_exact() { ushr_long(mix(salt), 32) as i32 } else { JavaRandom::from_entropy().next_int() }
}

/// Exchanges the generator behind [`random`] with `other` (`None` there takes one from the clock at the next call).
/// For the test harness, whose client and server share one thread: the client draws from its own, so that the
/// server's draws follow the single-player game's, where the level drew them all.
pub fn swap_shared(other: &mut Option<JavaRandom>) {
    std::mem::swap(&mut *SHARED.lock().unwrap_or_else(|e| e.into_inner()), other);
}

/// `Math.random()`, or in exact runs the next double of one seeded generator.
pub fn random() -> f64 {
    let mut shared = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    match shared.as_mut() {
        Some(random) => random.next_double(),
        None => shared.insert(JavaRandom::from_entropy()).next_double(),
    }
}

fn mix(z: i64) -> i64 {
    let z = (z ^ ushr_long(z, 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9_u64 as i64);
    let z = (z ^ ushr_long(z, 27)).wrapping_mul(0x94D0_49BB_1331_11EB_u64 as i64);
    z ^ ushr_long(z, 31)
}
