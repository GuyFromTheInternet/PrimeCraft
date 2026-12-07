//! Terrain against the Java PrimeCraft, bit for bit: every dimension's level source, five seeds, 32 chunks each, at
//! three stages (after `prepareHeights`, after `buildSurfaces`, and the finished terrain with caves). The data comes
//! from `tools/java-ref/TerrainRef.java`; regenerate it with
//!
//! ```text
//! "C:/Program Files/Java/jdk-25/bin/java" -cp D:/Downoloads/MinecraftMod/minecraft/bin tools/java-ref/TerrainRef.java \
//!     data crates/world/tests/data crates/worldgen/tests/data
//! ```
//!
//! Most chunks are checked by FNV-1a 64 hashes of their 32768 bytes; a few are kept whole in `terrain_full.bin.gz`, so
//! a mismatch there names the first block that differs.

use flate2::read::GzDecoder;
use pc_core::JavaRandom;
use pc_world::dimension::{Dimension, DimensionKind, FlatLayers};
use pc_worldgen::{
    ChunkBlocks, ChunkGenerator, TerrainScratch, hell_random_level_source, level_source_for, new_chunk_blocks,
};
use std::io::Read;

const TERRAIN: &str = include_str!("data/terrain.txt");
const FULL: &[u8] = include_bytes!("data/terrain_full.bin.gz");

fn lines(key: &str) -> Vec<Vec<&'static str>> {
    let found: Vec<Vec<&str>> = TERRAIN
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

fn int<T: std::str::FromStr>(s: &str) -> T
where
    T::Err: std::fmt::Debug,
{
    s.parse().unwrap()
}

fn fnv_bytes(b: &[u8]) -> u64 {
    b.iter().fold(0xcbf29ce484222325u64, |h, &x| (h ^ x as u64).wrapping_mul(0x100000001b3))
}

fn fnv_ints(v: &[i32]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for &x in v {
        for i in 0..8 {
            h = (h ^ ((x as i64 as u64 >> (i * 8)) & 0xff)).wrapping_mul(0x100000001b3);
        }
    }
    h
}

fn generator(dim: &str, seed: i64) -> ChunkGenerator {
    let kind = match dim {
        "normal" => DimensionKind::Normal,
        "hell" => DimensionKind::Hell,
        "sky" => DimensionKind::Sky,
        other => panic!("unknown dimension {other}"),
    };
    level_source_for(&Dimension::new(kind, seed), seed)
}

fn chunk_seed(x: i32, z: i32) -> JavaRandom {
    JavaRandom::new((x as i64).wrapping_mul(341873128712).wrapping_add((z as i64).wrapping_mul(132897987541)))
}

/// The three stages of one chunk: heights, heights and surfaces, and the finished terrain.
fn stages(generator: &ChunkGenerator, scratch: &mut TerrainScratch, x: i32, z: i32) -> [Box<ChunkBlocks>; 3] {
    let mut heights = new_chunk_blocks();
    let mut surfaces;
    match generator {
        ChunkGenerator::Random(s) => {
            s.biome_source.get_biome_block(&mut scratch.biome_block, x.wrapping_mul(16), z.wrapping_mul(16), 16, 16);
            s.prepare_heights(&mut scratch.noise, x, z, &mut heights, &scratch.biome_block);
            surfaces = heights.clone();
            let biomes = scratch.biome_block.biomes.clone();
            s.build_surfaces(&mut scratch.noise, &mut chunk_seed(x, z), x, z, &mut surfaces, &biomes);
        }
        ChunkGenerator::Hell(s) => {
            s.prepare_heights(&mut scratch.noise, x, z, &mut heights);
            surfaces = heights.clone();
            s.build_surfaces(&mut scratch.noise, &mut chunk_seed(x, z), x, z, &mut surfaces);
        }
        ChunkGenerator::Sky(s) => {
            s.biome_source.get_biome_block(&mut scratch.biome_block, x.wrapping_mul(16), z.wrapping_mul(16), 16, 16);
            s.prepare_heights(&mut scratch.noise, x, z, &mut heights, &scratch.biome_block);
            surfaces = heights.clone();
            let biomes = scratch.biome_block.biomes.clone();
            s.build_surfaces(&mut scratch.noise, &mut chunk_seed(x, z), x, z, &mut surfaces, &biomes);
        }
        ChunkGenerator::Flat(_) => unreachable!(),
    }
    let mut finished = new_chunk_blocks();
    generator.get_chunk(scratch, x, z, &mut finished);
    [heights, surfaces, finished]
}

#[test]
fn chunks_of_every_dimension() {
    let mut scratch = TerrainScratch::new();
    let mut current: Option<(String, i64, ChunkGenerator)> = None;
    let mut checked = std::collections::BTreeMap::<&str, usize>::new();
    let mut seeds = std::collections::BTreeSet::new();
    for v in lines("chunk") {
        let (dim, seed, x, z): (&str, i64, i32, i32) = (v[0], int(v[1]), int(v[2]), int(v[3]));
        if current.as_ref().is_none_or(|(d, s, _)| d != dim || *s != seed) {
            current = Some((dim.to_owned(), seed, generator(dim, seed)));
        }
        let generator = &current.as_ref().unwrap().2;
        let got = stages(generator, &mut scratch, x, z);
        for (stage, name) in ["prepareHeights", "buildSurfaces", "getChunk"].iter().enumerate() {
            assert_eq!(fnv_bytes(&got[stage][..]), hex(v[4 + stage]), "{dim}, seed {seed}, chunk {x}, {z}: {name}");
        }
        *checked.entry(v[0]).or_default() += 1;
        seeds.insert(seed);
    }
    assert!(seeds.len() >= 4, "{} seeds", seeds.len());
    for seed in [0, 1, -1] {
        assert!(seeds.iter().any(|&s: &i64| s.signum() == seed), "no seed of sign {seed}");
    }
    // The text seed, as the new-world screen makes it.
    assert!(seeds.contains(&(pc_core::java::string_hash("PrimeCraft") as i64)), "no text seed");
    for dim in ["normal", "hell", "sky"] {
        assert!(checked[dim] >= 4 * 32, "{dim}: {} chunks", checked[dim]);
    }
}

fn fnv_doubles(v: &[f64]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for &x in v {
        for i in 0..8 {
            h = (h ^ ((x.to_bits() >> (i * 8)) & 0xff)).wrapping_mul(0x100000001b3);
        }
    }
    h
}

/// The density grid (`getHeights`), which decides stone from air before any block is placed. Block hashes alone can
/// miss a difference in the last bits of the density; this cannot.
#[test]
fn density_grids() {
    let mut scratch = TerrainScratch::new();
    let mut blocks = new_chunk_blocks();
    let mut current: Option<(String, i64, ChunkGenerator)> = None;
    let mut checked = 0;
    for v in lines("density") {
        let (dim, seed, x, z): (&str, i64, i32, i32) = (v[0], int(v[1]), int(v[2]), int(v[3]));
        if current.as_ref().is_none_or(|(d, s, _)| d != dim || *s != seed) {
            current = Some((dim.to_owned(), seed, generator(dim, seed)));
        }
        match &current.as_ref().unwrap().2 {
            ChunkGenerator::Random(s) => {
                let (xb, zb) = (x.wrapping_mul(16), z.wrapping_mul(16));
                s.biome_source.get_biome_block(&mut scratch.biome_block, xb, zb, 16, 16);
                s.prepare_heights(&mut scratch.noise, x, z, &mut blocks, &scratch.biome_block);
            }
            ChunkGenerator::Hell(s) => s.prepare_heights(&mut scratch.noise, x, z, &mut blocks),
            ChunkGenerator::Sky(s) => {
                let (xb, zb) = (x.wrapping_mul(16), z.wrapping_mul(16));
                s.biome_source.get_biome_block(&mut scratch.biome_block, xb, zb, 16, 16);
                s.prepare_heights(&mut scratch.noise, x, z, &mut blocks, &scratch.biome_block);
            }
            ChunkGenerator::Flat(_) => unreachable!(),
        }
        let density = scratch.noise.heights();
        assert_eq!(density.len(), int::<usize>(v[4]), "{dim}: grid size");
        for s in &v[6..] {
            let (i, bits) = s.split_once(':').unwrap();
            let i: usize = int(i);
            assert_eq!(density[i].to_bits(), hex(bits), "{dim}, seed {seed}, chunk {x}, {z}: density {i}");
        }
        assert_eq!(fnv_doubles(density), hex(v[5]), "{dim}, seed {seed}, chunk {x}, {z}: density");
        checked += 1;
    }
    assert!(checked >= 3 * 4 * 32, "{checked} grids");
}

#[test]
fn whole_chunks() {
    let mut data = Vec::new();
    GzDecoder::new(FULL).read_to_end(&mut data).unwrap();
    let mut records = 0;
    let mut scratch = TerrainScratch::new();
    for record in data.chunks(4 + 8 + 4 + 4 + 32768) {
        let dim = i32::from_be_bytes(record[0..4].try_into().unwrap());
        let seed = i64::from_be_bytes(record[4..12].try_into().unwrap());
        let x = i32::from_be_bytes(record[12..16].try_into().unwrap());
        let z = i32::from_be_bytes(record[16..20].try_into().unwrap());
        let want = &record[20..];
        let generator = generator(["normal", "hell", "sky"][dim as usize], seed);
        let mut got = new_chunk_blocks();
        generator.get_chunk(&mut scratch, x, z, &mut got);
        if let Some(i) = (0..want.len()).find(|&i| got[i] != want[i]) {
            panic!(
                "dimension {dim}, seed {seed}, chunk {x}, {z}: first difference at x {} z {} y {}: {} where Java has {}",
                i >> 11,
                i >> 7 & 15,
                i & 127,
                got[i],
                want[i] as i8
            );
        }
        records += 1;
    }
    assert!(records >= 6, "{records} whole chunks");
}

#[test]
fn flat_chunks() {
    for v in lines("chunk_flat") {
        let layers = FlatLayers::parse(&v[0].replace('_', " ")).unwrap();
        let generator = level_source_for(&Dimension::new(DimensionKind::Flat(layers), 5), 5);
        let ChunkGenerator::Flat(flat) = &generator else { unreachable!() };
        assert_eq!(flat.get_surface_y(), int::<i32>(v[3]), "surface of {}", v[0]);
        let blocks = generator.generate(int(v[1]), int(v[2]));
        assert_eq!(fnv_bytes(&blocks[..]), hex(v[4]), "flat chunk {}, {} of {}", v[1], v[2], v[0]);
    }
}

#[test]
fn terrain_heights() {
    let mut scratch = TerrainScratch::new();
    for v in lines("terrain_height") {
        let (seed, xc, zc): (i64, i32, i32) = (int(v[0]), int(v[1]), int(v[2]));
        let ChunkGenerator::Random(source) = generator("normal", seed) else { unreachable!() };
        let heights = source.terrain_heights(&mut scratch, xc, zc);
        assert_eq!(fnv_ints(&heights), hex(v[3]), "terrainHeight, seed {seed}, chunk {xc}, {zc}");
        assert_eq!(source.terrain_height(xc.wrapping_mul(16), zc.wrapping_mul(16)), int::<i32>(v[4]));
        assert_eq!(source.terrain_height(xc.wrapping_mul(16) + 1, zc.wrapping_mul(16) + 1), int::<i32>(v[5]));
        assert_eq!(source.terrain_height(xc.wrapping_mul(16) + 15, zc.wrapping_mul(16) + 15), int::<i32>(v[6]));
    }
}

#[test]
fn hell_cosine_table() {
    let table = hell_random_level_source::cos_table();
    for key in ["hell_cos", "hell_cos_hot"] {
        let v = &lines(key)[0];
        for (i, bits) in v.iter().take(17).enumerate() {
            assert_eq!(table[i].to_bits(), hex(bits), "{key} {i}");
        }
    }
    // The platform's cosine is within an ulp of the JVM's.
    for (i, &c) in table.iter().enumerate() {
        let platform = (i as f64 * std::f64::consts::PI * 6.0 / 17.0).cos();
        assert!((platform.to_bits() as i64 - c.to_bits() as i64).abs() <= 1, "cos {i}");
    }
}
