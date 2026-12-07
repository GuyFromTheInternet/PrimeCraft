//! `pc_core::java::{sin, cos}` against HotSpot's `Math.sin` and `Math.cos` on x86-64 (JDK 25.0.1), bit for bit.
//!
//! `tests/data/java_math.txt` comes from `tools/java-ref/MathRef.java`:
//!
//! ```sh
//! "C:/Program Files/Java/jdk-25/bin/java.exe" tools/java-ref/MathRef.java all crates/core/tests/data/java_math.txt
//! ```
//!
//! The file holds explicit cases (every special value and threshold, and each range's first inputs) and, for each
//! range of inputs, digests of the inputs and of both functions' results. The inputs are made here exactly as
//! MathRef makes them, from `java.util.Random` with fixed seeds, so only the digests need checking in. The long sweep
//! is `#[ignore]`d; run it in release:
//!
//! ```sh
//! cargo test --release -p pc-core --test java_math_parity -- --ignored
//! ```
//!
//! Results are compared as raw bits, NaNs included. Gameplay could only ever see whether a result is NaN (Java's own
//! `Double.doubleToLongBits`, which saves use, folds every NaN into one), but the port gives the JVM's exact NaN, so
//! the test holds it to that.

use pc_core::java::{JavaRandom, cos, sin};
use std::f64::consts::PI;

const DATA: &str = include_str!("data/java_math.txt");
const SIGN: u64 = 0x8000_0000_0000_0000;
const FRACTION: u64 = 0x000F_FFFF_FFFF_FFFF;
const FNV_OFFSET: u64 = 0xCBF2_9CE4_8422_2325;

fn hex(s: &str) -> u64 {
    u64::from_str_radix(s, 16).unwrap_or_else(|_| panic!("bad hex {s:?}"))
}

fn lines(kind: &str) -> Vec<Vec<&'static str>> {
    let found: Vec<Vec<&str>> = DATA
        .lines()
        .filter_map(|l| {
            let mut words = l.split(' ');
            (words.next() == Some(kind)).then(|| words.collect())
        })
        .collect();
    assert!(!found.is_empty(), "no `{kind}` lines in java_math.txt");
    found
}

/// FNV-1a 64 over a value's 8 bytes, little-endian: MathRef's `fnv`.
fn fnv(mut h: u64, v: u64) -> u64 {
    for byte in v.to_le_bytes() {
        h ^= byte as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01B3);
    }
    h
}

/// MathRef's `gen`: the next input of a random range, with the same random calls in the same order.
fn generate(name: &str, r: &mut JavaRandom) -> f64 {
    let bits = f64::from_bits;
    match name {
        "tiny" => {
            let fraction = r.next_long() as u64 & (SIGN | FRACTION);
            bits(fraction | (r.next_int_bounded(0x303) as u64) << 52)
        }
        "subnormal" => bits(r.next_long() as u64 & (SIGN | FRACTION)),
        "small" => {
            let fraction = r.next_long() as u64 & (SIGN | FRACTION);
            bits(fraction | ((0x303 + r.next_int_bounded(0x3FF - 0x303)) as u64) << 52)
        }
        "unit" => (r.next_double() * 4.0 - 2.0) * PI,
        "medium" => {
            let fraction = r.next_long() as u64 & (SIGN | FRACTION);
            bits(fraction | ((0x3FF + r.next_int_bounded(0x40F - 0x3FF)) as u64) << 52)
        }
        "main_top" => (r.next_double() * 2.0 - 1.0) * 90112.0,
        "huge" => {
            let fraction = r.next_long() as u64 & (SIGN | FRACTION);
            bits(fraction | ((0x40F + r.next_int_bounded(0x7FF - 0x40F)) as u64) << 52)
        }
        "huge_low" => {
            let v = 90112.0 + r.next_double() * 16777216.0;
            if r.next_boolean() { -v } else { v }
        }
        "pi4" => {
            let big = r.next_long() as u64;
            let k = 1 + (big >> (1 + r.next_int_bounded(62))) as i64;
            let b = (k as f64 * (PI / 4.0)).to_bits().wrapping_add_signed((r.next_int_bounded(9) - 4) as i64);
            bits(if r.next_boolean() { b | SIGN } else { b })
        }
        "pi32" => {
            let n = 1 + r.next_int_bounded(1 << 21) as i64;
            let half = if r.next_boolean() { 0.5 } else { 0.0 };
            let b = ((n as f64 + half) * (PI / 32.0)).to_bits().wrapping_add_signed((r.next_int_bounded(9) - 4) as i64);
            bits(if r.next_boolean() { b | SIGN } else { b })
        }
        "bits" => bits(r.next_long() as u64),
        "deg" => {
            let f = match r.next_int_bounded(3) {
                0 => r.next_float() * 720.0 - 360.0,
                1 => (r.next_float() - 0.5) * 2.0e6,
                _ => f32::from_bits(r.next_int() as u32),
            };
            f as f64 * PI / 180.0
        }
        // BasicTree writes pi as 3.14159.
        #[allow(clippy::approx_constant)]
        "tree" => r.next_float() as f64 * 2.0 * 3.14159,
        "throw" => (r.next_float() * PI as f32 * 2.0) as f64,
        _ => panic!("unknown range {name}"),
    }
}

/// MathRef's `EDGES`: the thresholds the stubs test.
fn edges() -> Vec<u64> {
    let mut list = vec![0x0010_0000_0000_0000, 0x3030_0000_0000_0000, 0x40F6_0000_0000_0000, 0x7FF0_0000_0000_0000];
    for j in 0..=32u64 {
        for e in [1014 + 32 * j, 1042 + 32 * j] {
            if (0x40F..=0x7FE).contains(&e) {
                list.push(e << 52);
            }
        }
    }
    list
}

const EDGE_SPAN: u64 = 64;

/// MathRef's `fixed`: the i-th input of a range that takes no random numbers.
fn fixed(name: &str, i: u64, edges: &[u64]) -> f64 {
    let signed = |b: u64| f64::from_bits(if i & 1 != 0 { b | SIGN } else { b });
    match name {
        "exponents" => {
            let fractions = [0, 1, 0x8_0000_0000_0000, FRACTION];
            signed((i >> 3) << 52 | fractions[(i >> 1) as usize & 3])
        }
        "edges" => {
            let per = 4 * EDGE_SPAN;
            signed((edges[(i / per) as usize] + (i % per) / 2).wrapping_sub(EDGE_SPAN))
        }
        "deg_grid" => ((i as i32 - 2880) as f32 * 0.25) as f64 * PI / 180.0,
        _ => panic!("unknown range {name}"),
    }
}

/// Checks one `range` or `sweep` line: regenerates its inputs and compares the three digests.
fn check_range(v: &[&str]) {
    let (name, seed, count) = (v[0], v[1].parse::<i64>().unwrap(), v[2].parse::<u64>().unwrap());
    let edges = edges();
    let random = !matches!(name, "exponents" | "edges" | "deg_grid");
    let mut r = JavaRandom::new(seed);
    let (mut hx, mut hs, mut hc) = (FNV_OFFSET, FNV_OFFSET, FNV_OFFSET);
    for i in 0..count {
        let x = if random { generate(name, &mut r) } else { fixed(name, i, &edges) };
        hx = fnv(hx, x.to_bits());
        hs = fnv(hs, sin(x).to_bits());
        hc = fnv(hc, cos(x).to_bits());
    }
    assert_eq!(hx, hex(v[3]), "range {name}: the inputs differ from MathRef's, so the generator is wrong");
    assert_eq!(hs, hex(v[4]), "range {name}: sin differs from the JVM over {count} inputs");
    assert_eq!(hc, hex(v[5]), "range {name}: cos differs from the JVM over {count} inputs");
}

#[test]
fn explicit_cases() {
    let cases = lines("case");
    let mut failures = Vec::new();
    for v in &cases {
        let x = f64::from_bits(hex(v[1]));
        let (want_sin, want_cos) = (hex(v[2]), hex(v[3]));
        if sin(x).to_bits() != want_sin {
            failures.push(format!("sin({x:e} = {}) [{}]: {:x}, JVM {want_sin:x}", v[1], v[0], sin(x).to_bits()));
        }
        if cos(x).to_bits() != want_cos {
            failures.push(format!("cos({x:e} = {}) [{}]: {:x}, JVM {want_cos:x}", v[1], v[0], cos(x).to_bits()));
        }
    }
    assert!(failures.is_empty(), "{} of {} cases differ:\n{}", failures.len(), cases.len(), failures.join("\n"));
}

#[test]
fn first_inputs_of_each_range() {
    // The explicit cases tagged with a range are its first inputs: this ties the generators to MathRef's directly.
    let cases = lines("case");
    for v in lines("range").iter().filter(|v| !matches!(v[0], "exponents" | "edges" | "deg_grid")) {
        let mut r = JavaRandom::new(v[1].parse().unwrap());
        let first: Vec<_> = cases.iter().filter(|c| c[0] == v[0]).collect();
        assert!(!first.is_empty(), "no cases for range {}", v[0]);
        for (k, c) in first.iter().enumerate() {
            assert_eq!(generate(v[0], &mut r).to_bits(), hex(c[1]), "range {} input {k}", v[0]);
        }
    }
}

#[test]
fn ranges() {
    let ranges = lines("range");
    std::thread::scope(|s| {
        for v in &ranges {
            s.spawn(|| check_range(v));
        }
    });
}

/// Hundreds of millions of inputs: run in release (see the top of this file).
#[test]
#[ignore]
fn long_sweep() {
    let sweeps = lines("sweep");
    let total: u64 = sweeps.iter().map(|v| v[2].parse::<u64>().unwrap()).sum();
    let start = std::time::Instant::now();
    std::thread::scope(|s| {
        for v in &sweeps {
            s.spawn(|| check_range(v));
        }
    });
    println!("long sweep: {total} inputs, sin and cos each, in {:.1} s", start.elapsed().as_secs_f64());
}
