//! Noise, biomes and dimensions against the Java PrimeCraft, bit for bit. The data comes from
//! `tools/java-ref/TerrainRef.java`; regenerate it with
//!
//! ```text
//! "C:/Program Files/Java/jdk-25/bin/java" -cp D:/Downoloads/MinecraftMod/minecraft/bin tools/java-ref/TerrainRef.java \
//!     data crates/world/tests/data crates/worldgen/tests/data
//! ```
//!
//! Doubles and floats are compared as raw bits. Hashes are FNV-1a 64 over bytes, a double as its raw bits low byte
//! first, as the Java program computes them.

use pc_core::JavaRandom;
use pc_world::biome::{Biome, BiomeBlock, BiomeSource, MobSpawnerData, TreeKind};
use pc_world::dimension::{Dimension, DimensionKind, FlatLayers};
use pc_world::synth::{ImprovedNoise, PerlinNoise, PerlinSimplexNoise, SimplexNoise};

const NOISE: &str = include_str!("data/noise.txt");
const BIOMES: &str = include_str!("data/biomes.txt");
const DIMENSION: &str = include_str!("data/dimension.txt");

fn lines<'a>(data: &'a str, key: &str) -> Vec<Vec<&'a str>> {
    let found: Vec<Vec<&str>> = data
        .lines()
        .filter_map(|l| {
            let mut w = l.split(' ');
            (w.next() == Some(key)).then(|| w.collect())
        })
        .collect();
    assert!(!found.is_empty(), "no `{key}` lines");
    found
}

fn hex(s: &str) -> u64 {
    u64::from_str_radix(s, 16).unwrap_or_else(|_| panic!("bad hex {s}"))
}

fn dbl(s: &str) -> f64 {
    f64::from_bits(hex(s))
}

fn flt(s: &str) -> f32 {
    f32::from_bits(hex(s) as u32)
}

fn int<T: std::str::FromStr>(s: &str) -> T
where
    T::Err: std::fmt::Debug,
{
    s.parse().unwrap()
}

struct Fnv(u64);

impl Fnv {
    fn new() -> Self {
        Self(0xcbf29ce484222325)
    }
    fn byte(&mut self, b: u8) {
        self.0 ^= b as u64;
        self.0 = self.0.wrapping_mul(0x100000001b3);
    }
    fn long(&mut self, v: u64) {
        for i in 0..8 {
            self.byte((v >> (i * 8)) as u8);
        }
    }
    fn doubles(values: &[f64]) -> u64 {
        let mut h = Self::new();
        for v in values {
            h.long(v.to_bits());
        }
        h.0
    }
}

/// Checks a buffer against a hash and the " index:bits" samples after it.
fn check_buffer(buf: &[f64], hash: &str, samples: &[&str], what: &str) {
    for s in samples {
        let (i, bits) = s.split_once(':').unwrap();
        let i: usize = i.parse().unwrap();
        assert_eq!(buf[i].to_bits(), hex(bits), "{what}: value {i}");
    }
    assert_eq!(Fnv::doubles(buf), hex(hash), "{what}: hash");
}

#[test]
fn improved_noise() {
    let mut cases = 0;
    for v in lines(NOISE, "improved") {
        let n = ImprovedNoise::new(&mut JavaRandom::new(int(v[0])));
        assert_eq!((n.xo, n.yo, n.zo), (dbl(v[1]), dbl(v[2]), dbl(v[3])), "offsets, seed {}", v[0]);
    }
    let mut noise = None;
    for v in lines(NOISE, "improved_noise") {
        let seed: i64 = int(v[0]);
        let n = noise.get_or_insert_with(|| (seed, ImprovedNoise::new(&mut JavaRandom::new(seed))));
        if n.0 != seed {
            *n = (seed, ImprovedNoise::new(&mut JavaRandom::new(seed)));
        }
        let (x, y, z) = (dbl(v[1]), dbl(v[2]), dbl(v[3]));
        assert_eq!(n.1.noise(x, y, z).to_bits(), hex(v[4]), "noise({x}, {y}, {z}), seed {seed}");
        assert_eq!(n.1.get_value(x, y).to_bits(), hex(v[5]), "getValue({x}, {y}), seed {seed}");
        cases += 1;
    }
    for v in lines(NOISE, "improved_add") {
        let n = ImprovedNoise::new(&mut JavaRandom::new(int(v[0])));
        let (sx, sy, sz): (i32, i32, i32) = (int(v[4]), int(v[5]), int(v[6]));
        let mut buf = vec![dbl(v[11]); (sx * sy * sz) as usize];
        n.add(&mut buf, dbl(v[1]), dbl(v[2]), dbl(v[3]), sx, sy, sz, dbl(v[7]), dbl(v[8]), dbl(v[9]), dbl(v[10]));
        check_buffer(&buf, v[12], &v[13..], &format!("add {sx}x{sy}x{sz}, seed {}", v[0]));
        cases += 1;
    }
    assert!(cases > 500);
}

#[test]
fn perlin_noise() {
    for v in lines(NOISE, "perlin_value") {
        let n = PerlinNoise::new(&mut JavaRandom::new(int(v[0])), int(v[1]));
        assert_eq!(n.get_value(dbl(v[2]), dbl(v[3])).to_bits(), hex(v[4]), "getValue, seed {} levels {}", v[0], v[1]);
    }
    for v in lines(NOISE, "perlin_region") {
        let n = PerlinNoise::new(&mut JavaRandom::new(int(v[0])), int(v[1]));
        let (sx, sy, sz): (i32, i32, i32) = (int(v[5]), int(v[6]), int(v[7]));
        // A dirty buffer, to check it is cleared as Java clears it.
        let mut buf = vec![7.0; (sx * sy * sz) as usize];
        n.get_region(&mut buf, dbl(v[2]), dbl(v[3]), dbl(v[4]), sx, sy, sz, dbl(v[8]), dbl(v[9]), dbl(v[10]));
        check_buffer(&buf, v[11], &v[12..], &format!("getRegion {sx}x{sy}x{sz}, seed {} levels {}", v[0], v[1]));
    }
    for v in lines(NOISE, "perlin_region2") {
        let n = PerlinNoise::new(&mut JavaRandom::new(int(v[0])), int(v[1]));
        let mut buf = vec![0.0; 25];
        n.get_region_2d(&mut buf, int(v[2]), int(v[3]), 5, 5, dbl(v[4]), dbl(v[5]), 0.5);
        check_buffer(&buf, v[6], &v[7..], &format!("getRegion 2D, seed {} levels {}", v[0], v[1]));
    }
}

#[test]
fn simplex_noise() {
    for v in lines(NOISE, "simplex") {
        let n = SimplexNoise::new(&mut JavaRandom::new(int(v[0])));
        assert_eq!((n.xo, n.yo, n.zo), (dbl(v[1]), dbl(v[2]), dbl(v[3])), "offsets, seed {}", v[0]);
    }
    for v in lines(NOISE, "simplex_add") {
        let n = SimplexNoise::new(&mut JavaRandom::new(int(v[0])));
        let (w, h): (i32, i32) = (int(v[3]), int(v[4]));
        let mut buf = vec![dbl(v[8]); (w * h) as usize];
        n.add(&mut buf, dbl(v[1]), dbl(v[2]), w, h, dbl(v[5]), dbl(v[6]), dbl(v[7]));
        check_buffer(&buf, v[9], &v[10..], &format!("add {w}x{h}, seed {}", v[0]));
    }
    for v in lines(NOISE, "perlin_simplex") {
        let n = PerlinSimplexNoise::new(&mut JavaRandom::new(int(v[0])), int(v[1]));
        let (x, y) = (dbl(v[2]), dbl(v[3]));
        let (w, h): (i32, i32) = (int(v[4]), int(v[5]));
        let (xs, zs, freq, amp) = (dbl(v[6]), dbl(v[7]), dbl(v[8]), dbl(v[9]));
        let mut buf = vec![3.0; (w * h) as usize];
        n.get_region(&mut buf, x, y, w, h, xs, zs, freq);
        assert_eq!(Fnv::doubles(&buf), hex(v[10]), "getRegion, seed {} levels {}", v[0], v[1]);
        n.get_region_amp(&mut buf, x, y, w, h, xs, zs, freq, amp);
        check_buffer(&buf, v[11], &v[12..], &format!("getRegion amp, seed {} levels {}", v[0], v[1]));
    }
}

fn mobs(list: &[MobSpawnerData]) -> String {
    if list.is_empty() {
        return "-".into();
    }
    list.iter().map(|m| format!("{}*{}", m.entity_id, m.random_weight)).collect::<Vec<_>>().join(",")
}

#[test]
fn biome_data() {
    let map = lines(BIOMES, "biome_map")[0][0].as_bytes();
    for a in 0..64 {
        for b in 0..64 {
            let want = (map[a + b * 64] - b'a') as usize;
            let got = Biome::get_biome((a as f64 + 0.5) / 63.0, (b as f64 + 0.5) / 63.0);
            assert_eq!(got.id as usize, want, "map cell {a}, {b}");
        }
    }
    for v in lines(BIOMES, "biome") {
        let b = Biome::ALL[int::<usize>(v[0])];
        assert_eq!(b.name, v[1].replace('_', " "));
        assert_eq!(b.color, int::<i32>(v[2]), "{}", b.name);
        assert_eq!(b.top_material as i32, int::<i32>(v[3]), "{}", b.name);
        assert_eq!(b.material as i32, int::<i32>(v[4]), "{}", b.name);
        assert_eq!(b.leaf_color, int::<i32>(v[5]), "{}", b.name);
        assert_eq!(b.is_snow_covered(), int::<bool>(v[6]), "{}", b.name);
        assert_eq!(b.can_rain(), int::<bool>(v[7]), "{}", b.name);
        assert_eq!(mobs(b.enemies()), v[8], "{}", b.name);
        assert_eq!(mobs(b.friendlies()), v[9], "{}", b.name);
        assert_eq!(mobs(b.water_friendlies()), v[10], "{}", b.name);
    }
    for v in lines(BIOMES, "sky_color") {
        let b = Biome::ALL[int::<usize>(v[0])];
        for pair in &v[1..] {
            let (t, c) = pair.split_once(':').unwrap();
            assert_eq!(b.get_sky_color(flt(t)) as u32, hex(c) as u32, "{} at {}", b.name, flt(t));
        }
    }
    for v in lines(BIOMES, "trees") {
        let idx: usize = int(v[0]);
        let b = Biome::ALL[idx];
        let mut r = JavaRandom::new(idx as i64 * 31 + 5);
        for name in &v[1..41] {
            let want = match *name {
                "BasicTree" => TreeKind::BasicTree,
                "TreeFeature" => TreeKind::Tree,
                "BirchFeature" => TreeKind::Birch,
                "PineFeature" => TreeKind::Pine,
                "SpruceFeature" => TreeKind::Spruce,
                other => panic!("unknown tree {other}"),
            };
            assert_eq!(b.get_tree_feature(&mut r), want, "{}", b.name);
        }
        assert_eq!(v[41], "next");
        assert_eq!(r.next_int(), int::<i32>(v[42]), "{}: random calls", b.name);
    }
}

#[test]
fn biome_source() {
    let mut sources: Vec<(i64, BiomeSource)> = Vec::new();
    let mut source = |seed: i64| -> BiomeSource {
        if let Some((_, s)) = sources.iter().find(|(k, _)| *k == seed) {
            return s.clone();
        }
        let s = BiomeSource::new(seed);
        sources.push((seed, s.clone()));
        s
    };
    let mut block = BiomeBlock::new();
    let mut chunks = 0;
    for v in lines(BIOMES, "biome_block") {
        let (seed, x, z): (i64, i32, i32) = (int(v[0]), int(v[1]), int(v[2]));
        source(seed).get_biome_block(&mut block, x, z, 16, 16);
        assert_eq!(Fnv::doubles(&block.temperatures[..256]), hex(v[3]), "temperatures, seed {seed} at {x}, {z}");
        assert_eq!(Fnv::doubles(&block.downfalls[..256]), hex(v[4]), "downfalls, seed {seed} at {x}, {z}");
        let mut h = Fnv::new();
        for b in &block.biomes {
            h.long(b.id as u64);
        }
        assert_eq!(h.0, hex(v[5]), "biomes, seed {seed} at {x}, {z}");
        chunks += 1;
    }
    assert!(chunks >= 4 * 32, "{chunks} chunks");
    for v in lines(BIOMES, "biome_block_full") {
        let (seed, x, z): (i64, i32, i32) = (int(v[0]), int(v[1]), int(v[2]));
        source(seed).get_biome_block(&mut block, x, z, 16, 16);
        for (i, cell) in v[3..].iter().enumerate() {
            let mut w = cell.split(':');
            assert_eq!(
                block.biomes[i].id as usize,
                int::<usize>(w.next().unwrap()),
                "biome {i}, seed {seed} at {x}, {z}"
            );
            assert_eq!(block.temperatures[i].to_bits(), hex(w.next().unwrap()), "temperature {i}, seed {seed}");
            assert_eq!(block.downfalls[i].to_bits(), hex(w.next().unwrap()), "downfall {i}, seed {seed}");
        }
    }
    let mut temps = Vec::new();
    for v in lines(BIOMES, "temperature_block") {
        let (seed, x, z): (i64, i32, i32) = (int(v[0]), int(v[1]), int(v[2]));
        source(seed).get_temperature_block(&mut temps, x, z, 16, 16);
        assert_eq!(Fnv::doubles(&temps), hex(v[3]), "getTemperatureBlock, seed {seed} at {x}, {z}");
    }
    for v in lines(BIOMES, "biome_one") {
        let (seed, x, z): (i64, i32, i32) = (int(v[0]), int(v[1]), int(v[2]));
        let s = source(seed);
        let sample = s.sample(x, z);
        assert_eq!(sample.biome.id as usize, int::<usize>(v[3]), "getBiome, seed {seed} at {x}, {z}");
        assert_eq!(s.get_biome(x, z).id as usize, int::<usize>(v[3]));
        assert_eq!(sample.temperature.to_bits(), hex(v[4]), "temperature, seed {seed} at {x}, {z}");
        assert_eq!(sample.downfall.to_bits(), hex(v[5]), "downfall, seed {seed} at {x}, {z}");
        assert_eq!(s.get_temperature(x, z).to_bits(), hex(v[6]), "getTemperature, seed {seed} at {x}, {z}");
    }
}

fn dimension(name: &str) -> Dimension {
    let kind = match name {
        "normal" => DimensionKind::Normal,
        "hell" => DimensionKind::Hell,
        "sky" => DimensionKind::Sky,
        "flat" => DimensionKind::Flat(FlatLayers::default_layers()),
        other => panic!("unknown dimension {other}"),
    };
    Dimension::new(kind, 99)
}

#[test]
fn dimensions() {
    for v in lines(DIMENSION, "dim") {
        let d = dimension(v[0]);
        assert_eq!(d.id, int::<i32>(v[1]), "{}", v[0]);
        assert_eq!(d.foggy, int::<bool>(v[2]), "{}", v[0]);
        assert_eq!(d.ultra_warm, int::<bool>(v[3]), "{}", v[0]);
        assert_eq!(d.has_ceiling, int::<bool>(v[4]), "{}", v[0]);
        assert_eq!(d.may_respawn(), int::<bool>(v[5]), "{}", v[0]);
        assert_eq!(d.get_cloud_height().to_bits(), hex(v[6]) as u32, "{}", v[0]);
        assert_eq!(d.has_lower_sky(), int::<bool>(v[7]), "{}", v[0]);
        for (i, r) in v[8..24].iter().enumerate() {
            assert_eq!(d.brightness_ramp[i].to_bits(), hex(r) as u32, "{} ramp {i}", v[0]);
        }
    }
    let mut ticks = 0;
    for v in lines(DIMENSION, "time_of_day") {
        let d = dimension(v[0]);
        let a = flt(v[1]);
        let mut h = Fnv::new();
        for t in 0..24000 {
            h.long(d.get_time_of_day(t, a).to_bits() as i32 as i64 as u64);
        }
        for pair in &v[3..] {
            let (t, want) = pair.split_once(':').unwrap();
            assert_eq!(d.get_time_of_day(int(t), a).to_bits(), hex(want) as u32, "{} tick {t} a {a}", v[0]);
        }
        assert_eq!(h.0, hex(v[2]), "{}: getTimeOfDay over every tick at a = {a}", v[0]);
        ticks += 24000;
    }
    assert_eq!(ticks, 4 * 3 * 24000);
    for v in lines(DIMENSION, "time_of_day_odd") {
        let d = dimension(v[0]);
        for triple in &v[1..] {
            let mut w = triple.split(':');
            let (t, a, want) = (int::<i64>(w.next().unwrap()), flt(w.next().unwrap()), hex(w.next().unwrap()));
            assert_eq!(d.get_time_of_day(t, a).to_bits(), want as u32, "{} time {t} a {a}", v[0]);
        }
    }
    for v in lines(DIMENSION, "sky_colors") {
        let d = dimension(v[0]);
        let (mut sun, mut fog) = (Fnv::new(), Fnv::new());
        for i in 0..=2000 {
            let td = i as f32 / 2000.0;
            match d.get_sunrise_color(td, 0.0) {
                None => sun.long(-1i64 as u64),
                Some(c) => c.iter().for_each(|v| sun.long(v.to_bits() as i32 as i64 as u64)),
            }
            let f = d.get_fog_color(td, 0.0);
            fog.long(f.x.to_bits());
            fog.long(f.y.to_bits());
            fog.long(f.z.to_bits());
        }
        assert_eq!(sun.0, hex(v[1]), "{}: getSunriseColor", v[0]);
        assert_eq!(fog.0, hex(v[2]), "{}: getFogColor", v[0]);
    }
}
