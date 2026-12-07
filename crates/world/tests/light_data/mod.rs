//! Reading LightRef's files (tools/java-ref/LightRef.java), and checking light against the rule, for the light tests.

#![allow(dead_code)]

use flate2::read::GzDecoder;
use pc_world::chunk::{FlatChunk, LevelChunk};
use pc_world::dimension::DimensionKind;
use pc_world::level::{Level, LevelInfo};
use pc_world::light::LightLayer;
use pc_world::light::rules::{LightView, rule_value};
use std::io::Read;

pub const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data");

/// A big-endian reader over the decompressed file, as Java's `DataInputStream`.
pub struct Input {
    pub bytes: Vec<u8>,
    pub at: usize,
}

impl Input {
    pub fn open(name: &str) -> Input {
        let file = std::fs::File::open(format!("{DATA}/{name}")).unwrap_or_else(|e| panic!("{name}: {e}"));
        let mut bytes = Vec::new();
        GzDecoder::new(file).read_to_end(&mut bytes).expect("gzip");
        Input { bytes, at: 0 }
    }

    pub fn take(&mut self, n: usize) -> &[u8] {
        let s = &self.bytes[self.at..self.at + n];
        self.at += n;
        s
    }

    pub fn u8(&mut self) -> u8 {
        self.take(1)[0]
    }

    pub fn int(&mut self) -> i32 {
        i32::from_be_bytes(self.take(4).try_into().unwrap())
    }

    pub fn long(&mut self) -> i64 {
        i64::from_be_bytes(self.take(8).try_into().unwrap())
    }

    pub fn utf(&mut self) -> String {
        let n = u16::from_be_bytes(self.take(2).try_into().unwrap()) as usize;
        String::from_utf8(self.take(n).to_vec()).expect("ASCII")
    }

    /// A flat nibble array, one value per place.
    pub fn nibbles(&mut self) -> Vec<u8> {
        self.take(16384).iter().flat_map(|&b| [b & 15, b >> 4]).collect()
    }

    /// A diff: a count, then index and value for each nibble that differs from `from`.
    pub fn apply_diff(&mut self, from: &[u8]) -> (Vec<u8>, usize) {
        let mut to = from.to_vec();
        let n = self.int() as usize;
        for _ in 0..n {
            let i = self.int() as usize;
            to[i] = self.u8();
        }
        (to, n)
    }
}

/// The chunk positions of a square, x-major.
pub fn chunk_positions(x0: i32, z0: i32, x1: i32, z1: i32) -> Vec<(i32, i32)> {
    (x0..=x1).flat_map(|x| (z0..=z1).map(move |z| (x, z))).collect()
}

pub fn fnv(bytes: &[u8]) -> i64 {
    let mut h = 0xcbf29ce484222325u64;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h as i64
}

/// One layer of a loaded chunk's light, one value per place in the flat layout.
pub fn light_of(level: &Level, cx: i32, cz: i32, layer: LightLayer) -> Vec<u8> {
    let chunk = level.get_chunk(cx, cz).expect("loaded");
    let mut out = vec![0u8; 32768];
    for x in 0..16 {
        for z in 0..16 {
            for y in 0..128 {
                out[(x << 11 | z << 7 | y) as usize] = chunk.get_brightness(layer, x, y, z) as u8;
            }
        }
    }
    out
}

/// The level as the rule reads it.
pub struct LevelView<'a>(pub &'a Level);

impl LightView for LevelView<'_> {
    fn loaded(&self, x: i32, z: i32) -> bool {
        self.0.has_chunk(x >> 4, z >> 4)
    }
    fn tile(&self, x: i32, y: i32, z: i32) -> i32 {
        self.0.get_tile(x, y, z)
    }
    fn data(&self, x: i32, y: i32, z: i32) -> i32 {
        self.0.get_data(x, y, z)
    }
    fn light(&self, sky: bool, x: i32, y: i32, z: i32) -> i32 {
        self.0.get_brightness_layer(if sky { LightLayer::Sky } else { LightLayer::Block }, x, y, z)
    }
    fn sky_lit(&self, x: i32, y: i32, z: i32) -> bool {
        self.0.can_see_sky(x, y, z)
    }
}

/// Places in the chunk whose light is not what the rule gives from its neighbours.
pub fn inconsistent(level: &Level, cx: i32, cz: i32, sky: bool) -> usize {
    let view = LevelView(level);
    let layer = if sky { LightLayer::Sky } else { LightLayer::Block };
    let mut n = 0;
    for x in cx * 16..cx * 16 + 16 {
        for z in cz * 16..cz * 16 + 16 {
            for y in 0..128 {
                if rule_value(&view, sky, x, y, z) != level.get_brightness_layer(layer, x, y, z) {
                    n += 1;
                }
            }
        }
    }
    n
}

/// A file's head: the scene, its chunks as b1.7.3 made them, and which are compared. The input is left at the stage
/// count.
pub struct Scene {
    pub name: String,
    pub dimension: DimensionKind,
    pub has_ceiling: bool,
    pub seed: i64,
    /// Loaded chunks `cx0, cz0, cx1, cz1`, inclusive.
    pub loaded: [i32; 4],
    /// Compared chunks, the same way.
    pub compared: [i32; 4],
    /// Each loaded chunk's blocks and data, x-major.
    pub chunks: Vec<((i32, i32), FlatChunk)>,
}

impl Scene {
    pub fn read(input: &mut Input) -> Scene {
        assert_eq!(input.take(8), b"PCLIGHT1");
        let name = input.utf();
        let dimension = match input.int() {
            0 => DimensionKind::Normal,
            -1 => DimensionKind::Hell,
            d => panic!("dimension {d}"),
        };
        let has_ceiling = dimension == DimensionKind::Hell;
        let seed = input.long();
        let [lx0, lz0, lx1, lz1, kx0, kz0, kx1, kz1] = std::array::from_fn(|_| input.int());
        let chunks = chunk_positions(lx0, lz0, lx1, lz1)
            .into_iter()
            .map(|pos| {
                let mut flat = FlatChunk::zeroed();
                flat.blocks.copy_from_slice(input.take(32768));
                flat.data.copy_from_slice(input.take(16384));
                (pos, flat)
            })
            .collect();
        Scene {
            name,
            dimension,
            has_ceiling,
            seed,
            loaded: [lx0, lz0, lx1, lz1],
            compared: [kx0, kz0, kx1, kz1],
            chunks,
        }
    }

    /// The scene from the named file in tests/data, with its input left at the stage count.
    pub fn open(file: &str) -> (Scene, Input) {
        let mut input = Input::open(file);
        (Scene::read(&mut input), input)
    }

    /// An empty level for the scene.
    pub fn level(&self) -> Level {
        Level::new(LevelInfo::new(self.seed, "ref"), self.dimension.clone())
    }

    /// The chunk at this index of [`Scene::chunks`], with its blocks only and its heightmap worked out (b1.7.3 never
    /// worked one out for a Nether chunk), unlit.
    pub fn chunk(&self, i: usize) -> Box<LevelChunk> {
        let ((cx, cz), flat) = &self.chunks[i];
        let mut chunk = LevelChunk::from_flat(*cx, *cz, flat);
        if !self.has_ceiling {
            chunk.recalc_heightmap_only();
        }
        Box::new(chunk)
    }

    pub fn loaded_positions(&self) -> Vec<(i32, i32)> {
        let [x0, z0, x1, z1] = self.loaded;
        chunk_positions(x0, z0, x1, z1)
    }

    pub fn compared_positions(&self) -> Vec<(i32, i32)> {
        let [x0, z0, x1, z1] = self.compared;
        chunk_positions(x0, z0, x1, z1)
    }
}

/// Both layers of every loaded chunk's light, in a fixed order, to compare whole levels.
pub fn all_light(level: &Level, positions: &[(i32, i32)]) -> Vec<Vec<u8>> {
    positions
        .iter()
        .flat_map(|&(cx, cz)| [light_of(level, cx, cz, LightLayer::Sky), light_of(level, cx, cz, LightLayer::Block)])
        .collect()
}

/// Places off the rule in every chunk listed, both layers (sky light only without a ceiling).
pub fn inconsistent_anywhere(level: &Level, positions: &[(i32, i32)], has_ceiling: bool) -> usize {
    positions
        .iter()
        .map(|&(cx, cz)| {
            let sky = if has_ceiling { 0 } else { inconsistent(level, cx, cz, true) };
            sky + inconsistent(level, cx, cz, false)
        })
        .sum()
}
