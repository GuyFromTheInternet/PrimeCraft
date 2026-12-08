//! What the parity tests share: reading the Java reference data, and comparing Java's printed values with Rust's.
//!
//! The data comes from `tools/java-ref/WorldRef.java` (its header has the commands). Floats are raw bits in hex;
//! doubles are Java's shortest decimal, which parses back to the same bits; booleans are 1 and 0; icons are names
//! with `~u`, `~v` or `~uv` when mirrored. A Java value of `ERR:<exception>` means Java threw there; the tests skip it
//! and do not call the Rust side for it.

#![allow(dead_code)]

use pc_core::{Aabb, HitResult};
use pc_world::block::Icon;
use pc_world::stats::PlayerStat;
use std::collections::BTreeMap;
use std::fmt::Display;
use std::io::Read;
use std::sync::Mutex;

/// The reference file `tests/data/<name>`, ungzipped.
pub fn read_gz(name: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data").join(name);
    let file = std::fs::File::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut text = String::new();
    flate2::read::GzDecoder::new(file).read_to_string(&mut text).expect("gzip");
    text
}

/// The stats a scene's players were awarded, by stat id, as `tools/java-ref/AwardsRef.java` counts Java's.
pub struct Awards(Mutex<BTreeMap<i32, i32>>);

impl Awards {
    pub const fn new() -> Self {
        Awards(Mutex::new(BTreeMap::new()))
    }

    /// A reference player's `awardStat`: a stat Java had as null is passed over.
    pub fn record(&self, stat: PlayerStat, count: i32) {
        if let Some(stat) = stat.stat() {
            let mut awards = self.0.lock().unwrap();
            let total = awards.entry(stat.id).or_insert(0);
            *total = total.wrapping_add(count);
        }
    }

    /// The awards so far, as "id=count ..." by id; none are left after.
    pub fn take(&self) -> String {
        let awards = std::mem::take(&mut *self.0.lock().unwrap());
        awards.iter().map(|(id, count)| format!("{id}={count}")).collect::<Vec<_>>().join(" ")
    }
}

/// What Java's players were awarded in a scene, from `stats_awards.txt.gz`: the line `awards <scene> = ...`.
pub fn java_awards(scene: &str) -> String {
    read_gz("stats_awards.txt.gz")
        .lines()
        .find_map(|l| l.strip_prefix("awards ")?.strip_prefix(scene)?.strip_prefix(" =").map(|a| a.trim().to_owned()))
        .unwrap_or_else(|| panic!("no awards for {scene}"))
}

/// One Rust value, to compare with one Java token.
#[derive(Clone, Debug)]
pub enum V {
    S(String),
    D(f64),
}

impl V {
    pub fn matches(&self, java: &str) -> bool {
        match self {
            V::S(s) => s == java,
            V::D(d) => java.parse::<f64>().is_ok_and(|j| j.to_bits() == d.to_bits() || (j.is_nan() && d.is_nan())),
        }
    }
}

impl Display for V {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            V::S(s) => f.write_str(s),
            V::D(d) => write!(f, "{d:?}"),
        }
    }
}

pub fn s(v: impl Display) -> V {
    V::S(v.to_string())
}

pub fn b(v: bool) -> V {
    V::S(if v { "1" } else { "0" }.to_owned())
}

/// A float as Java's `Integer.toHexString(Float.floatToRawIntBits(v))`.
pub fn f(v: f32) -> V {
    V::S(format!("{:x}", v.to_bits()))
}

pub fn d(v: f64) -> V {
    V::D(v)
}

pub fn opt(v: Option<&str>) -> V {
    s(v.unwrap_or("null"))
}

pub fn icon(i: Icon) -> V {
    let mut name = i.name.to_owned();
    if i.flip_u || i.flip_v {
        name.push('~');
        if i.flip_u {
            name.push('u');
        }
        if i.flip_v {
            name.push('v');
        }
    }
    V::S(name)
}

pub fn aabb(a: &Aabb) -> Vec<V> {
    vec![d(a.x0), d(a.y0), d(a.z0), d(a.x1), d(a.y1), d(a.z1)]
}

pub fn opt_aabb(a: Option<Aabb>) -> Vec<V> {
    match a {
        Some(a) => aabb(&a),
        None => vec![s("none")],
    }
}

pub fn hit(h: Option<HitResult>) -> Vec<V> {
    match h {
        Some(HitResult::Tile { x, y, z, face, pos }) => vec![s(x), s(y), s(z), s(face), d(pos.x), d(pos.y), d(pos.z)],
        Some(other) => vec![s(format!("{other:?}"))],
        None => vec![s("none")],
    }
}

pub fn parse_aabb(t: &[&str]) -> Aabb {
    let p = |i: usize| t[i].parse::<f64>().unwrap();
    Aabb::new(p(0), p(1), p(2), p(3), p(4), p(5))
}

pub fn is_err(java: &str) -> bool {
    java.starts_with("ERR:")
}

/// Java's `Arrays.hashCode(byte[])`.
pub fn java_hash(bytes: &[u8]) -> i32 {
    bytes.iter().fold(1i32, |h, &b| h.wrapping_mul(31).wrapping_add(b as i8 as i32))
}

/// Collects mismatches, so one run shows many, then fails with the first of them.
#[derive(Default)]
pub struct Mismatches {
    pub list: Vec<String>,
    pub count: usize,
    pub checked: usize,
}

impl Mismatches {
    /// Compares a whole value (several tokens) with Java's tokens. A Java `ERR:` value is skipped.
    pub fn whole(&mut self, ctx: impl Display, java: &[&str], rust: &[V]) {
        if java.len() == 1 && is_err(java[0]) {
            return;
        }
        self.checked += 1;
        let same = java.len() == rust.len() && java.iter().zip(rust).all(|(j, r)| r.matches(j));
        if !same {
            let rust: Vec<String> = rust.iter().map(|v| v.to_string()).collect();
            self.note(format!("{ctx}\n    java: {}\n    rust: {}", java.join(" "), rust.join(" ")));
        }
    }

    /// Compares a list, one Java token per entry, asking Rust for entry `i` only where Java did not throw.
    pub fn each(&mut self, ctx: impl Display, java: &[&str], mut rust: impl FnMut(usize) -> V) {
        let mut wrong = Vec::new();
        for (i, j) in java.iter().enumerate() {
            if is_err(j) {
                continue;
            }
            self.checked += 1;
            let r = rust(i);
            if !r.matches(j) {
                wrong.push(format!("[{i}] java {j} rust {r}"));
            }
        }
        if !wrong.is_empty() {
            let more = if wrong.len() > 4 { format!(" (and {} more)", wrong.len() - 4) } else { String::new() };
            self.note(format!("{ctx}: {}{more}", wrong[..wrong.len().min(4)].join(", ")));
        }
    }

    pub fn note(&mut self, text: String) {
        self.count += 1;
        if self.list.len() < 400 {
            self.list.push(text);
        }
    }

    pub fn finish(self, what: &str) {
        assert!(self.checked > 0, "{what}: nothing was compared");
        if self.count > 0 {
            panic!("{what}: {} of {} values differ from Java:\n{}", self.count, self.checked, self.list.join("\n"));
        }
        eprintln!("{what}: {} values match Java", self.checked);
    }
}
