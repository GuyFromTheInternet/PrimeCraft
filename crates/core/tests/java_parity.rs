//! pc-core against a real JVM. `tests/data/java_ref.txt` comes from `java tools/java-ref/JavaRef.java`; regenerate it
//! after adding keys there. Every value is compared bit for bit.

use pc_core::java::{JavaRandom, hsb_to_rgb, strict_log, string_hash};
use pc_core::mth;

fn reference() -> Vec<(String, Vec<String>)> {
    include_str!("data/java_ref.txt")
        .lines()
        .filter(|l| !l.is_empty())
        .map(|l| {
            let mut words = l.split(' ').map(str::to_owned);
            let key = words.next().unwrap();
            (key, words.collect())
        })
        .collect()
}

fn lines(key: &str) -> Vec<Vec<String>> {
    let found: Vec<_> = reference().into_iter().filter(|(k, _)| k == key).map(|(_, v)| v).collect();
    assert!(!found.is_empty(), "no `{key}` lines in java_ref.txt");
    found
}

fn hex64(s: &str) -> u64 {
    u64::from_str_radix(s, 16).unwrap()
}

fn hex32(s: &str) -> u32 {
    u32::from_str_radix(s, 16).unwrap()
}

#[test]
fn next_int() {
    for v in lines("int") {
        let mut r = JavaRandom::new(v[0].parse().unwrap());
        for want in &v[1..] {
            assert_eq!(r.next_int(), want.parse::<i32>().unwrap(), "seed {}", v[0]);
        }
    }
}

#[test]
fn next_int_bounded() {
    for v in lines("intb") {
        let bound: i32 = v[1].parse().unwrap();
        let mut r = JavaRandom::new(v[0].parse().unwrap());
        for want in &v[2..] {
            assert_eq!(r.next_int_bounded(bound), want.parse::<i32>().unwrap(), "seed {} bound {bound}", v[0]);
        }
    }
}

#[test]
fn next_long() {
    for v in lines("long") {
        let mut r = JavaRandom::new(v[0].parse().unwrap());
        for want in &v[1..] {
            assert_eq!(r.next_long(), want.parse::<i64>().unwrap(), "seed {}", v[0]);
        }
    }
}

#[test]
fn next_float_and_double() {
    for v in lines("float") {
        let mut r = JavaRandom::new(v[0].parse().unwrap());
        for want in &v[1..] {
            assert_eq!(r.next_float().to_bits(), hex32(want), "seed {}", v[0]);
        }
    }
    for v in lines("double") {
        let mut r = JavaRandom::new(v[0].parse().unwrap());
        for want in &v[1..] {
            assert_eq!(r.next_double().to_bits(), hex64(want), "seed {}", v[0]);
        }
    }
}

#[test]
fn next_boolean() {
    for v in lines("bool") {
        let mut r = JavaRandom::new(v[0].parse().unwrap());
        for want in &v[1..] {
            assert_eq!(r.next_boolean(), want == "1", "seed {}", v[0]);
        }
    }
}

#[test]
fn next_gaussian() {
    for v in lines("gauss") {
        let mut r = JavaRandom::new(v[0].parse().unwrap());
        for (i, want) in v[1..].iter().enumerate() {
            assert_eq!(r.next_gaussian().to_bits(), hex64(want), "seed {} draw {i}", v[0]);
        }
    }
}

#[test]
fn mixed_calls_share_one_stream() {
    for v in lines("mixed") {
        let mut r = JavaRandom::new(v[0].parse().unwrap());
        for chunk in v[1..].chunks(4) {
            assert_eq!(r.next_int_bounded(16), chunk[0].parse::<i32>().unwrap());
            assert_eq!(r.next_float().to_bits(), hex32(&chunk[1]));
            assert_eq!(r.next_gaussian().to_bits(), hex64(&chunk[2]));
            assert_eq!(r.next_long(), chunk[3].parse::<i64>().unwrap());
        }
    }
}

#[test]
fn strict_log_is_fdlibm() {
    for v in lines("log") {
        for pair in &v {
            let (x, want) = pair.split_once(':').unwrap();
            let x = f64::from_bits(hex64(x));
            assert_eq!(strict_log(x).to_bits(), hex64(want), "log({x:e})");
        }
    }
}

#[test]
fn mth_sin_table() {
    let hash = mth::sin_table().iter().fold(0i32, |h, v| h.wrapping_mul(31).wrapping_add(v.to_bits() as i32));
    assert_eq!(hash, lines("mth_sin_hash")[0][0].parse::<i32>().unwrap(), "sine table differs from Java's");

    for pair in &lines("mth_sin")[0] {
        let (i, want) = pair.split_once(':').unwrap();
        let i: usize = i.parse().unwrap();
        // Mth.sin indexes by (int)(a * 10430.378F) & 65535; find an angle that lands on entry i.
        let a = (i as f32 + 0.5) / 10430.378;
        assert_eq!(((a * 10430.378) as i32 & 65535) as usize, i);
        assert_eq!(mth::sin(a).to_bits(), hex32(want), "Mth.sin entry {i}");
    }
}

#[test]
fn string_hash_code() {
    let strings = ["", "a", "PrimeCraft", "Glacier", "404", "Консент", "The quick brown fox jumps over the lazy dog"];
    let want = &lines("strhash")[0];
    for (s, w) in strings.iter().zip(want) {
        assert_eq!(string_hash(s), w.parse::<i32>().unwrap(), "{s:?}");
    }
}

#[test]
fn awt_hsb_to_rgb() {
    for quad in &lines("hsb")[0] {
        let v: Vec<&str> = quad.split(':').collect();
        let (h, s, b) = (f32::from_bits(hex32(v[0])), f32::from_bits(hex32(v[1])), f32::from_bits(hex32(v[2])));
        assert_eq!(hsb_to_rgb(h, s, b), v[3].parse::<i32>().unwrap(), "HSBtoRGB({h}, {s}, {b})");
    }
}
