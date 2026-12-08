//! `JavaHashSet` against `java.util.HashSet` on JDK 25: b1.7.3's `ChunkPos` and `TilePos`, and `Integer`, through
//! adds, removes and clears, with the iteration order compared after each step that matters. The keys fill buckets
//! until they become trees, split them in resizes and shrink them back to lists.
//!
//! Regenerate the data with (see tools/java-ref/HashSetRef.java):
//!
//! ```sh
//! "C:/Program Files/Java/jdk-25/bin/java.exe" -cp D:/Downoloads/MinecraftMod/minecraft/bin \
//!   tools/java-ref/HashSetRef.java | gzip -9n > crates/world/tests/data/java_hash_set.txt.gz
//! ```

mod common;

use common::read_gz;
use pc_core::pos::{BlockPos, ChunkPos};
use pc_world::level::JavaHashSet;
use pc_world::level::java_hash_set::JavaHash;

enum AnySet {
    Chunk(JavaHashSet<ChunkPos>),
    Tile(JavaHashSet<BlockPos>),
    Int(JavaHashSet<i32>),
}

fn parse(t: &[&str]) -> Vec<i32> {
    t.iter().map(|w| w.parse().unwrap()).collect()
}

/// Runs one line on a set of `K`, made from `width` numbers a key; gives a complaint if it differs.
fn step<K: JavaHash>(
    set: &mut JavaHashSet<K>,
    t: &[&str],
    width: usize,
    key: impl Fn(&[i32]) -> K,
    show: impl Fn(K) -> Vec<i32>,
) -> Option<String> {
    match t[0] {
        "clear" => {
            set.clear();
            None
        }
        "a" | "r" => {
            let v = parse(&t[1..=width]);
            let want = t[width + 1] == "1";
            let got = if t[0] == "a" { set.insert(key(&v)) } else { set.remove(&key(&v)) };
            (got != want).then(|| format!("gave {got}"))
        }
        "o" => {
            let want = parse(&t[1..]);
            let mut got = vec![set.len() as i32];
            got.extend(set.iter().flat_map(&show));
            if got != want {
                let first = got.iter().zip(&want).position(|(a, b)| a != b).unwrap_or(got.len().min(want.len()));
                return Some(format!("order differs at number {first} of {} (java has {})", got.len(), want.len()));
            }
            assert_eq!(set.iter().count(), set.len());
            None
        }
        other => panic!("unknown line {other}"),
    }
}

#[test]
fn hash_set_orders_match_java() {
    let data = read_gz("java_hash_set.txt.gz");
    let mut set: Option<AnySet> = None;
    let mut orders = 0;
    let mut wrong = Vec::new();
    for (n, line) in data.lines().enumerate() {
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        let t: Vec<&str> = line.split(' ').collect();
        if t[0] == "new" {
            set = Some(match t[1] {
                "chunk" => AnySet::Chunk(JavaHashSet::new()),
                "tile" => AnySet::Tile(JavaHashSet::new()),
                "int" => AnySet::Int(JavaHashSet::new()),
                k => panic!("unknown key {k}"),
            });
            continue;
        }
        if t[0] == "o" {
            orders += 1;
        }
        let complaint = match set.as_mut().expect("a set") {
            AnySet::Chunk(s) => step(s, &t, 2, |v| ChunkPos::new(v[0], v[1]), |c| vec![c.x, c.z]),
            AnySet::Tile(s) => step(s, &t, 3, |v| BlockPos::new(v[0], v[1], v[2]), |p| vec![p.x, p.y, p.z]),
            AnySet::Int(s) => step(s, &t, 1, |v| v[0], |i| vec![i]),
        };
        if let Some(c) = complaint {
            wrong.push(format!("line {}: {line:.60}: {c}", n + 1));
            if wrong.len() > 10 {
                break;
            }
        }
    }
    assert!(wrong.is_empty(), "JavaHashSet differs from java.util.HashSet:\n{}", wrong.join("\n"));
    assert!(orders > 40, "only {orders} orders compared");
    println!("java_hash_set: {orders} orders match Java");
}
