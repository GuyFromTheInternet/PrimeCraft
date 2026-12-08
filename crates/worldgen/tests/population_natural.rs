//! Generation and population through the port, against b1.7.3's own: WP24's light scenes (crates/world/tests/data,
//! made by tools/java-ref/LightRef.java) hold every loaded chunk's blocks and data after b1.7.3 made and populated
//! them, and the natural files the heightmaps and light that left. This makes the same chunks in the same order and
//! compares all of it (WP24's open question 3).
//!
//! LightRef's level: the scene's seed, the level's random seeded with it, b1.7.3's light. Its chunk source made only
//! the chunks asked for (a read elsewhere saw air: [`MissingChunks::Air`]), x-major over the 5 × 5 chunks round the
//! scene's centre, and drained the light after each.

use flate2::read::GzDecoder;
use pc_core::JavaRandom;
use pc_world::dimension::DimensionKind;
use pc_world::level::{Level, LevelInfo};
use pc_world::light::LightMode;
use pc_worldgen::{LevelGenerator, MissingChunks};
use std::io::Read;

const WORLD_DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../world/tests/data");

/// A big-endian reader over a gzipped file, as Java's `DataInputStream`.
struct Input {
    bytes: Vec<u8>,
    at: usize,
}

impl Input {
    fn open(name: &str) -> Input {
        let file = std::fs::File::open(format!("{WORLD_DATA}/{name}")).unwrap_or_else(|e| panic!("{name}: {e}"));
        let mut bytes = Vec::new();
        GzDecoder::new(file).read_to_end(&mut bytes).expect("gzip");
        Input { bytes, at: 0 }
    }

    fn take(&mut self, n: usize) -> &[u8] {
        let s = &self.bytes[self.at..self.at + n];
        self.at += n;
        s
    }

    fn int(&mut self) -> i32 {
        i32::from_be_bytes(self.take(4).try_into().unwrap())
    }

    fn long(&mut self) -> i64 {
        i64::from_be_bytes(self.take(8).try_into().unwrap())
    }

    fn utf(&mut self) -> String {
        let n = u16::from_be_bytes(self.take(2).try_into().unwrap()) as usize;
        String::from_utf8(self.take(n).to_vec()).unwrap()
    }
}

/// How many bytes of two arrays differ.
fn differing(a: &[u8], b: &[u8]) -> usize {
    a.iter().zip(b).filter(|(x, y)| x != y).count()
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Tally {
    chunks: usize,
    blocks: usize,
    data: usize,
    heightmap: usize,
    sky: usize,
    block_light: usize,
}

/// Makes the scene's loaded chunks through the port and counts, over all of them, the bytes that differ from
/// b1.7.3's: blocks, data nibbles (as bytes of two), heightmap, sky and block light (as bytes of two nibbles).
fn run(scene_file: &str, natural_file: &str) -> Tally {
    let mut scene = Input::open(scene_file);
    assert_eq!(scene.take(8), b"PCLIGHT1");
    let name = scene.utf();
    let kind = match scene.int() {
        0 => DimensionKind::Normal,
        -1 => DimensionKind::Hell,
        d => panic!("dimension {d}"),
    };
    let seed = scene.long();
    let [lx0, lz0, lx1, lz1, _, _, _, _] = std::array::from_fn(|_| scene.int());
    let mut natural = Input::open(natural_file);
    assert_eq!(natural.take(8), b"PCNATUR1");
    assert_eq!(natural.utf(), name);

    let mut level = Level::new(LevelInfo::new(seed, "ref"), kind);
    level.set_light_mode(LightMode::B173);
    level.random = JavaRandom::new(seed);
    let mut generator = LevelGenerator::new(&level.dimension, seed);
    generator.missing_chunks = MissingChunks::Air;
    for cx in lx0..=lx1 {
        for cz in lz0..=lz1 {
            generator.create_chunk(&mut level, cx, cz);
            while level.update_lights() {}
        }
    }

    let mut tally = Tally::default();
    for cx in lx0..=lx1 {
        for cz in lz0..=lz1 {
            let chunk = level.get_chunk(cx, cz).expect("made");
            let flat = chunk.to_flat();
            tally.chunks += 1;
            tally.blocks += differing(&flat.blocks, scene.take(32768));
            tally.data += differing(&flat.data, scene.take(16384));
            tally.heightmap += differing(&chunk.heightmap, natural.take(256));
            tally.sky += differing(&flat.sky_light, natural.take(16384));
            tally.block_light += differing(&flat.block_light, natural.take(16384));
        }
    }
    tally
}

fn exact(chunks: usize) -> Tally {
    Tally { chunks, ..Tally::default() }
}

#[test]
fn overworld_scene_is_made_as_b173_made_it() {
    assert_eq!(run("light_overworld.bin.gz", "light_overworld_natural.bin.gz"), exact(25));
}

#[test]
fn caves_scene_is_made_as_b173_made_it() {
    assert_eq!(run("light_caves.bin.gz", "light_caves_natural.bin.gz"), exact(25));
}

#[test]
fn nether_scene_is_made_as_b173_made_it() {
    assert_eq!(run("light_nether.bin.gz", "light_nether_natural.bin.gz"), exact(25));
}
