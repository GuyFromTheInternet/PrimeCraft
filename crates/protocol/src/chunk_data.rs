//! Chunk data as it crosses: whole chunks ([`ChunkSnapshot`]) and boxes of blocks ([`BlockRegion`]). (Java: the data
//! of `BlockRegionUpdatePacket`, from `Level.getBlocksAndData` and `LevelChunk.getBlocksAndData` on b1.7.3's server.)
//!
//! Both are immutable once made and shared through an `Arc` by every player they go to: the in-memory link hands the
//! same snapshot to each, and the TCP link compresses it once, on a worker, and sends the same bytes to each.
//!
//! - A **whole chunk** is a copy of its sections, made on the tick thread ([`ChunkSnapshot::capture`]). Its wire form
//!   lists the sections that exist, each with its blocks, data, block light and sky light; a layer that holds one value
//!   everywhere is that value. It is deflated whole.
//! - A **box** keeps b1.7.3's region layout (blocks, then data, block light and sky light as nibble pairs, column by
//!   column), which [`pc_world::level::Level::set_blocks_and_data`] reads, and is deflated as b1.7.3 deflated it.
//!
//! Both carry their light, so a client's chunk comes in [`LightState::Joined`] (docs/reports/WP08.md).

use crate::codec::DecodeError;
use flate2::Compression;
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use pc_world::chunk::data_layer::{DataLayer, SECTION_BYTES, SECTION_NIBBLES};
use pc_world::chunk::level_chunk::SECTIONS;
use pc_world::chunk::{LevelChunk, Section};
use pc_world::level::Level;
use pc_world::light::{LightLayer, LightState};
use std::fmt;
use std::io::{Read, Write};
use std::sync::OnceLock;

/// How hard chunk data is deflated: zlib's level 6, b1.7.3's `Deflater(-1)`. The report's measurements show what a
/// lower level saves in time and costs in bytes.
pub const COMPRESSION_LEVEL: u32 = 6;

/// The largest whole chunk's wire form: the section mask, and eight sections with every array.
pub const MAX_CHUNK_BYTES: usize = 1 + SECTIONS * (1 + SECTION_NIBBLES + 3 * SECTION_BYTES);

/// The largest box: sixteen whole chunks' worth of b1.7.3's region layout.
pub const MAX_REGION_BYTES: usize = 16 * 16 * 128 * 16 * 5 / 2;

/// The flags of a section in a chunk's wire form.
const ALL_AIR: u8 = 1;
const DATA_UNIFORM: u8 = 2;
const BLOCK_LIGHT_UNIFORM: u8 = 4;
const SKY_LIGHT_UNIFORM: u8 = 8;

/// A whole chunk, frozen: its blocks, data and light, section by section. See the module docs.
pub struct ChunkSnapshot {
    pub x: i32,
    pub z: i32,
    /// The sections that differ from an absent one (air, data and block light 0, sky light 15).
    sections: [Option<Section>; SECTIONS],
    /// The deflated wire form, made the first time a TCP link needs it.
    compressed: OnceLock<Box<[u8]>>,
}

impl ChunkSnapshot {
    /// Copies a chunk's sections. This runs on the tick thread: it copies at most 80 KB and allocates nothing more.
    pub fn capture(chunk: &LevelChunk) -> Self {
        let sections = std::array::from_fn(|s| chunk.section(s).filter(|section| !section.is_default()).cloned());
        Self::from_sections(chunk.x, chunk.z, sections)
    }

    /// A snapshot of these sections; absent ones read as air with sky light 15.
    pub fn from_sections(x: i32, z: i32, sections: [Option<Section>; SECTIONS]) -> Self {
        ChunkSnapshot { x, z, sections, compressed: OnceLock::new() }
    }

    /// Section `s` (0-7), if the chunk keeps it.
    pub fn section(&self, s: usize) -> Option<&Section> {
        self.sections[s].as_ref()
    }

    /// The chunk as the client's level keeps it: these sections, the heightmap from the blocks (b1.7.3's client ran
    /// `recalcHeightmapOnly` on a chunk that came), and its light taken as settled.
    pub fn to_level_chunk(&self) -> LevelChunk {
        let mut chunk = LevelChunk::new(self.x, self.z);
        for (s, section) in self.sections.iter().enumerate() {
            *chunk.section_mut(s) = section.clone().unwrap_or_default();
        }
        chunk.compact();
        chunk.recalc_heightmap_only();
        chunk.light_state = LightState::Joined;
        chunk
    }

    /// The wire form before compression. See the module docs.
    pub fn write_uncompressed(&self, out: &mut Vec<u8>) {
        let mask = self.sections.iter().enumerate().fold(0u8, |m, (s, sec)| m | u8::from(sec.is_some()) << s);
        out.push(mask);
        for section in self.sections.iter().flatten() {
            let layers = [&section.data, &section.block_light, &section.sky_light];
            let uniform = layers.map(DataLayer::uniform);
            let mut flags = 0;
            if section.non_air_count() == 0 {
                flags |= ALL_AIR;
            }
            for (i, u) in uniform.iter().enumerate() {
                if u.is_some() {
                    flags |= DATA_UNIFORM << i;
                }
            }
            out.push(flags);
            if flags & ALL_AIR == 0 {
                out.extend_from_slice(&section.blocks_bytes());
            }
            for (layer, u) in layers.iter().zip(uniform) {
                match u {
                    Some(v) => out.push(v),
                    None => out.extend_from_slice(&layer.to_bytes()),
                }
            }
        }
    }

    /// The length of [`Self::write_uncompressed`]'s output, without writing it.
    pub fn uncompressed_len(&self) -> usize {
        1 + self
            .sections
            .iter()
            .flatten()
            .map(|section| {
                let blocks = if section.non_air_count() == 0 { 0 } else { SECTION_NIBBLES };
                let layers = [&section.data, &section.block_light, &section.sky_light];
                1 + blocks + layers.iter().map(|l| if l.uniform().is_some() { 1 } else { SECTION_BYTES }).sum::<usize>()
            })
            .sum::<usize>()
    }

    /// The deflated wire form. The first caller compresses; later ones, and other players' links, share the bytes.
    pub fn compressed(&self) -> &[u8] {
        self.compressed.get_or_init(|| {
            let mut raw = Vec::with_capacity(MAX_CHUNK_BYTES);
            self.write_uncompressed(&mut raw);
            deflate(&raw)
        })
    }

    /// Whether the compressed form has been made.
    pub fn is_compressed(&self) -> bool {
        self.compressed.get().is_some()
    }

    /// About how many bytes the chunk takes on the wire: its compressed size once known, otherwise a quarter of its
    /// raw size (about what deflate makes of terrain).
    pub fn estimated_size(&self) -> usize {
        16 + match self.compressed.get() {
            Some(bytes) => bytes.len(),
            None => self.uncompressed_len() / 4,
        }
    }

    /// Reads a chunk from its deflated wire form.
    pub fn decompress(x: i32, z: i32, compressed: &[u8]) -> Result<Self, DecodeError> {
        let raw = inflate(compressed, MAX_CHUNK_BYTES)?;
        let mut snapshot = Self::read_uncompressed(x, z, &raw)?;
        snapshot.compressed = OnceLock::from(Box::<[u8]>::from(compressed));
        Ok(snapshot)
    }

    /// Reads a chunk from its wire form before compression.
    pub fn read_uncompressed(x: i32, z: i32, raw: &[u8]) -> Result<Self, DecodeError> {
        let mut p = 0usize;
        let mut take = |n: usize| -> Result<&[u8], DecodeError> {
            let bytes = raw.get(p..p + n).ok_or(DecodeError::Truncated)?;
            p += n;
            Ok(bytes)
        };
        let mask = take(1)?[0];
        let mut sections: [Option<Section>; SECTIONS] = Default::default();
        for (s, slot) in sections.iter_mut().enumerate() {
            if mask & 1 << s == 0 {
                continue;
            }
            let flags = take(1)?[0];
            if flags & !(ALL_AIR | DATA_UNIFORM | BLOCK_LIGHT_UNIFORM | SKY_LIGHT_UNIFORM) != 0 {
                return Err(DecodeError::Invalid("unknown section flags"));
            }
            let mut blocks = [0u8; SECTION_NIBBLES];
            if flags & ALL_AIR == 0 {
                blocks.copy_from_slice(take(SECTION_NIBBLES)?);
            }
            let mut layers = [[0u8; SECTION_BYTES]; 3];
            for (i, layer) in layers.iter_mut().enumerate() {
                if flags & DATA_UNIFORM << i != 0 {
                    let v = take(1)?[0];
                    if v > 15 {
                        return Err(DecodeError::Invalid("a uniform layer above 15"));
                    }
                    layer.fill(v | v << 4);
                } else {
                    layer.copy_from_slice(take(SECTION_BYTES)?);
                }
            }
            let [data, block_light, sky_light] = &layers;
            *slot = Some(Section::from_arrays(&blocks, data, sky_light, block_light));
        }
        if p != raw.len() {
            return Err(DecodeError::Invalid("bytes after a chunk's sections"));
        }
        Ok(Self::from_sections(x, z, sections))
    }
}

/// Two snapshots are equal when they hold the same chunk: the same place and the same values, however their layers
/// are stored.
impl PartialEq for ChunkSnapshot {
    fn eq(&self, other: &Self) -> bool {
        if (self.x, self.z) != (other.x, other.z) {
            return false;
        }
        let (mut a, mut b) = (Vec::new(), Vec::new());
        self.write_uncompressed(&mut a);
        other.write_uncompressed(&mut b);
        a == b
    }
}

impl fmt::Debug for ChunkSnapshot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mask: Vec<usize> = (0..SECTIONS).filter(|&s| self.sections[s].is_some()).collect();
        f.debug_struct("ChunkSnapshot").field("x", &self.x).field("z", &self.z).field("sections", &mask).finish()
    }
}

/// A box of blocks in b1.7.3's region layout (`Level.getBlocksAndData`): for each chunk the box touches, the blocks
/// column by column (`x`, then `z`, then `y`), then the data, block light and sky light as nibble pairs in the same
/// order. Its size is b1.7.3's `xs * ys * zs * 5 / 2` bytes.
pub struct BlockRegion {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub xs: i32,
    pub ys: i32,
    pub zs: i32,
    data: Box<[u8]>,
    compressed: OnceLock<Box<[u8]>>,
}

impl BlockRegion {
    /// The bytes a box of this size takes (b1.7.3's `xs * ys * zs * 5 / 2`).
    pub fn len_for(xs: i32, ys: i32, zs: i32) -> usize {
        (xs as usize * ys as usize * zs as usize) * 5 / 2
    }

    /// Whether b1.7.3's client could read a box of this size, within [`MAX_REGION_BYTES`]. b1.7.3 sent each side less
    /// one in a byte, so 1 to 256.
    pub fn valid_size(xs: i32, ys: i32, zs: i32) -> bool {
        [xs, ys, zs].iter().all(|s| (1..=256).contains(s)) && Self::len_for(xs, ys, zs) <= MAX_REGION_BYTES
    }

    /// A box from its bytes, which must be [`Self::len_for`] long.
    pub fn new(x: i32, y: i32, z: i32, xs: i32, ys: i32, zs: i32, data: Vec<u8>) -> Self {
        assert!(Self::valid_size(xs, ys, zs), "a box of {xs} x {ys} x {zs} is too big to send");
        assert_eq!(data.len(), Self::len_for(xs, ys, zs), "a box's bytes");
        BlockRegion { x, y, z, xs, ys, zs, data: data.into_boxed_slice(), compressed: OnceLock::new() }
    }

    /// `Level.getBlocksAndData(x, y, z, xs, ys, zs)` on b1.7.3's server: the box from the level's chunks. Where a chunk
    /// is missing its part is zeros.
    pub fn capture(level: &Level, x: i32, y: i32, z: i32, xs: i32, ys: i32, zs: i32) -> Self {
        let mut data = vec![0u8; Self::len_for(xs, ys, zs)];
        let xc0 = x >> 4;
        let zc0 = z >> 4;
        let xc1 = (x + xs - 1) >> 4;
        let zc1 = (z + zs - 1) >> 4;
        let mut p = 0usize;
        let y0 = y.max(0);
        let y1 = (y + ys).min(128);
        for i in xc0..=xc1 {
            let x0 = (x - i * 16).max(0);
            let x1 = (x + xs - i * 16).min(16);
            for j in zc0..=zc1 {
                let z0 = (z - j * 16).max(0);
                let z1 = (z + zs - j * 16).min(16);
                p = match level.get_chunk(i, j) {
                    Some(chunk) => chunk_blocks_and_data(chunk, &mut data, x0, y0, z0, x1, y1, z1, p),
                    // b1.7.3's `EmptyLevelChunk.getBlocksAndData` returned the length alone, not `p` plus it; the
                    // server never met one (its chunks in view are loaded). This adds `p`, as
                    // `Level::set_blocks_and_data` does on the other side.
                    None => {
                        p + pc_world::chunk::empty_level_chunk::set_blocks_and_data_len(x0, y0, z0, x1, y1, z1) as usize
                    }
                };
            }
        }
        BlockRegion::new(x, y, z, xs, ys, zs, data)
    }

    /// The bytes, as [`pc_world::level::Level::set_blocks_and_data`] takes them.
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// Writes the box into a level (`Level.setBlocksAndData`), as b1.7.3's client did with a region that came.
    pub fn apply(&self, level: &mut Level) {
        level.set_blocks_and_data(self.x, self.y, self.z, self.xs, self.ys, self.zs, &self.data);
    }

    /// The deflated bytes, made once.
    pub fn compressed(&self) -> &[u8] {
        self.compressed.get_or_init(|| deflate(&self.data))
    }

    pub fn is_compressed(&self) -> bool {
        self.compressed.get().is_some()
    }

    /// About how many bytes the box takes on the wire.
    pub fn estimated_size(&self) -> usize {
        24 + match self.compressed.get() {
            Some(bytes) => bytes.len(),
            None => self.data.len() / 4,
        }
    }

    /// Reads a box from its deflated bytes.
    pub fn decompress(
        x: i32,
        y: i32,
        z: i32,
        xs: i32,
        ys: i32,
        zs: i32,
        compressed: &[u8],
    ) -> Result<Self, DecodeError> {
        if !Self::valid_size(xs, ys, zs) {
            return Err(DecodeError::Invalid("a block region's size"));
        }
        let len = Self::len_for(xs, ys, zs);
        let data = inflate(compressed, len)?;
        if data.len() != len {
            return Err(DecodeError::Invalid("a block region's length"));
        }
        let region = BlockRegion::new(x, y, z, xs, ys, zs, data);
        region.compressed.set(Box::from(compressed)).expect("a new region is not compressed yet");
        Ok(region)
    }
}

impl PartialEq for BlockRegion {
    fn eq(&self, other: &Self) -> bool {
        (self.x, self.y, self.z, self.xs, self.ys, self.zs) == (other.x, other.y, other.z, other.xs, other.ys, other.zs)
            && self.data == other.data
    }
}

impl fmt::Debug for BlockRegion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BlockRegion")
            .field("at", &(self.x, self.y, self.z))
            .field("size", &(self.xs, self.ys, self.zs))
            .field("bytes", &self.data.len())
            .finish()
    }
}

/// `LevelChunk.getBlocksAndData` (b1.7.3's server): copies the box `x0..x1, y0..y1, z0..z1` of one chunk into `data`
/// from `p`, and returns where it stopped. The nibble layers are copied in pairs from the even `y` at or below `y0`,
/// `(y1 - y0) / 2` pairs a column, as Java's `System.arraycopy` of the packed arrays did.
fn chunk_blocks_and_data(
    chunk: &LevelChunk,
    data: &mut [u8],
    x0: i32,
    y0: i32,
    z0: i32,
    x1: i32,
    y1: i32,
    z1: i32,
    mut p: usize,
) -> usize {
    for x in x0..x1 {
        for z in z0..z1 {
            for y in y0..y1 {
                data[p] = chunk.get_tile(x, y, z) as u8;
                p += 1;
            }
        }
    }
    let pairs = ((y1 - y0) / 2) as usize;
    let nibble = |layer: usize, x: i32, y: i32, z: i32| -> u8 {
        if y >= 128 {
            return 0;
        }
        (match layer {
            0 => chunk.get_data(x, y, z),
            1 => chunk.get_brightness(LightLayer::Block, x, y, z),
            _ => chunk.get_brightness(LightLayer::Sky, x, y, z),
        } & 15) as u8
    };
    for layer in 0..3 {
        for x in x0..x1 {
            for z in z0..z1 {
                let y_start = y0 & !1;
                for k in 0..pairs {
                    let y = y_start + 2 * k as i32;
                    data[p] = nibble(layer, x, y, z) | nibble(layer, x, y + 1, z) << 4;
                    p += 1;
                }
            }
        }
    }
    p
}

/// Raw deflate. b1.7.3's `Deflater` added zlib's two-byte header and four-byte checksum; they are left out here, since
/// the frame already gives the length and TCP checks the bytes.
fn deflate(bytes: &[u8]) -> Box<[u8]> {
    let mut encoder =
        DeflateEncoder::new(Vec::with_capacity(bytes.len() / 4 + 64), Compression::new(COMPRESSION_LEVEL));
    encoder.write_all(bytes).expect("deflating into memory");
    encoder.finish().expect("deflating into memory").into_boxed_slice()
}

/// Inflates at most `max` bytes; more is an error.
fn inflate(bytes: &[u8], max: usize) -> Result<Vec<u8>, DecodeError> {
    let mut out = Vec::with_capacity(max.min(1 << 20));
    DeflateDecoder::new(bytes)
        .take(max as u64 + 1)
        .read_to_end(&mut out)
        .map_err(|_| DecodeError::Invalid("bad compressed data"))?;
    if out.len() > max {
        return Err(DecodeError::Invalid("compressed data too long"));
    }
    Ok(out)
}
