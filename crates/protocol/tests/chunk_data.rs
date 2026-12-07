//! Chunk snapshots and block regions: every shape survives compression, and a chunk comes back block for block.

mod common;

use common::Rng;
use pc_protocol::chunk_data::{BlockRegion, ChunkSnapshot, MAX_CHUNK_BYTES};
use pc_world::chunk::level_chunk::SECTIONS;
use pc_world::chunk::{LevelChunk, Section};
use pc_world::dimension::DimensionKind;
use pc_world::level::{Level, LevelInfo};
use pc_world::light::LightLayer;

fn through_the_wire(chunk: &ChunkSnapshot) -> ChunkSnapshot {
    let back = ChunkSnapshot::decompress(chunk.x, chunk.z, chunk.compressed()).expect("decompresses");
    assert_eq!(&back, chunk);
    back
}

fn same_chunk(a: &LevelChunk, b: &LevelChunk) {
    for x in 0..16 {
        for z in 0..16 {
            for y in 0..128 {
                assert_eq!(a.get_tile(x, y, z), b.get_tile(x, y, z), "block at {x} {y} {z}");
                assert_eq!(a.get_data(x, y, z), b.get_data(x, y, z), "data at {x} {y} {z}");
                for layer in [LightLayer::Sky, LightLayer::Block] {
                    assert_eq!(a.get_brightness(layer, x, y, z), b.get_brightness(layer, x, y, z), "{layer:?} light");
                }
            }
        }
    }
}

#[test]
fn every_shape_of_chunk() {
    let mut rng = Rng::new(3);
    let mut shapes: Vec<[Option<Section>; SECTIONS]> = vec![Default::default()];
    // Each section alone, in each of its shapes.
    for s in 0..SECTIONS {
        for _ in 0..4 {
            let mut sections: [Option<Section>; SECTIONS] = Default::default();
            sections[s] = Some(rng.section());
            shapes.push(sections);
        }
    }
    // All of them; and sections present but empty, dark, or lit.
    shapes.push(std::array::from_fn(|_| Some(rng.section())));
    shapes.push(std::array::from_fn(|_| Some(Section::new(15))));
    shapes.push(std::array::from_fn(|_| Some(Section::new(0))));
    for _ in 0..20 {
        shapes.push(std::array::from_fn(|_| rng.bool().then(|| rng.section())));
    }
    for sections in shapes {
        let snapshot = ChunkSnapshot::from_sections(rng.i32() >> 4, rng.i32() >> 4, sections);
        let back = through_the_wire(&snapshot);
        // And as a level's chunk, then captured again.
        let chunk = back.to_level_chunk();
        same_chunk(&chunk, &snapshot.to_level_chunk());
        let again = ChunkSnapshot::capture(&chunk);
        same_chunk(&again.to_level_chunk(), &chunk);
    }
}

#[test]
fn a_chunk_comes_back_block_for_block() {
    let mut rng = Rng::new(11);
    let mut chunk = LevelChunk::new(-3, 7);
    for _ in 0..5000 {
        let (x, y, z) = (rng.below(16) as i32, rng.below(128) as i32, rng.below(16) as i32);
        chunk.set_block_raw(x, y, z, rng.below(96) as i32);
        chunk.set_data_raw(x, y, z, rng.below(16) as i32);
        chunk.set_brightness_raw(LightLayer::Block, x, y, z, rng.below(16) as i32);
        chunk.set_brightness_raw(LightLayer::Sky, x, y, z, rng.below(16) as i32);
    }
    let snapshot = ChunkSnapshot::capture(&chunk);
    let back = through_the_wire(&snapshot).to_level_chunk();
    assert_eq!((back.x, back.z), (-3, 7));
    same_chunk(&back, &chunk);
}

#[test]
fn compression_happens_once_and_is_shared() {
    let snapshot = std::sync::Arc::new(Rng::new(5).chunk());
    assert!(!snapshot.is_compressed());
    let first = snapshot.compressed().as_ptr();
    let other = snapshot.clone();
    assert!(other.is_compressed());
    assert_eq!(other.compressed().as_ptr(), first);
}

#[test]
fn bad_chunk_data_is_refused() {
    let snapshot = Rng::new(8).chunk();
    let good = snapshot.compressed();
    assert!(ChunkSnapshot::decompress(0, 0, &good[..good.len() / 2]).is_err());
    assert!(ChunkSnapshot::decompress(0, 0, b"not deflate at all").is_err());

    let mut raw = Vec::new();
    snapshot.write_uncompressed(&mut raw);
    assert!(ChunkSnapshot::read_uncompressed(0, 0, &raw).is_ok());
    let mut trailing = raw.clone();
    trailing.push(0);
    assert!(ChunkSnapshot::read_uncompressed(0, 0, &trailing).is_err());
    assert!(ChunkSnapshot::read_uncompressed(0, 0, &raw[..raw.len() - 1]).is_err());
    // One section, all air, with a uniform data value of 16.
    assert!(ChunkSnapshot::read_uncompressed(0, 0, &[1, 0b1111, 16, 0, 15]).is_err());
    // An unknown flag.
    assert!(ChunkSnapshot::read_uncompressed(0, 0, &[1, 0x10]).is_err());

    // A bomb: a megabyte of zeros deflates to a kilobyte, and is refused before it is all inflated.
    let bomb = {
        use std::io::Write;
        let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
        e.write_all(&vec![0u8; MAX_CHUNK_BYTES * 4]).unwrap();
        e.finish().unwrap()
    };
    assert!(bomb.len() < 8192);
    assert!(ChunkSnapshot::decompress(0, 0, &bomb).is_err());
}

fn level_with_chunks(rng: &mut Rng, fill: bool) -> Level {
    let mut level = Level::new(LevelInfo::new(1, "regions"), DimensionKind::Normal);
    for cx in -1..=1 {
        for cz in -1..=1 {
            let mut chunk = LevelChunk::new(cx, cz);
            if fill {
                for _ in 0..3000 {
                    let (x, y, z) = (rng.below(16) as i32, rng.below(128) as i32, rng.below(16) as i32);
                    chunk.set_block_raw(x, y, z, 1 + rng.below(90) as i32);
                    chunk.set_data_raw(x, y, z, rng.below(16) as i32);
                    chunk.set_brightness_raw(LightLayer::Block, x, y, z, rng.below(16) as i32);
                    chunk.set_brightness_raw(LightLayer::Sky, x, y, z, rng.below(16) as i32);
                }
            }
            level.insert_chunk(Box::new(chunk));
        }
    }
    level
}

#[test]
fn regions_cross_and_apply() {
    let mut rng = Rng::new(21);
    let from = level_with_chunks(&mut rng, true);
    for _ in 0..40 {
        let (xs, ys, zs) = (1 + rng.below(20) as i32, 2 * (1 + rng.below(20) as i32), 1 + rng.below(20) as i32);
        let (x, y, z) = (rng.below(24) as i32 - 16, 2 * rng.below(40) as i32, rng.below(24) as i32 - 16);
        let region = BlockRegion::capture(&from, x, y, z, xs, ys, zs);
        let back = BlockRegion::decompress(x, y, z, xs, ys, zs, region.compressed()).unwrap();
        assert_eq!(back, region);
        let mut to = level_with_chunks(&mut rng, false);
        back.apply(&mut to);
        for xx in x..x + xs {
            for zz in z..z + zs {
                for yy in y.max(0)..(y + ys).min(128) {
                    assert_eq!(to.get_tile(xx, yy, zz), from.get_tile(xx, yy, zz), "block at {xx} {yy} {zz}");
                    assert_eq!(to.get_data(xx, yy, zz), from.get_data(xx, yy, zz), "data at {xx} {yy} {zz}");
                }
            }
        }
        assert_eq!(BlockRegion::capture(&to, x, y, z, xs, ys, zs), region);
    }
}

#[test]
fn a_region_over_a_missing_chunk_is_zeros_there() {
    let mut rng = Rng::new(4);
    let level = level_with_chunks(&mut rng, true);
    // From chunk 1 into chunk 2, which the level does not have.
    let region = BlockRegion::capture(&level, 24, 0, 0, 16, 128, 16);
    assert_eq!(region.data().len(), BlockRegion::len_for(16, 128, 16));
    // Each chunk's part whole, one after the other: chunk 1's half, then chunk 2's, which is zeros.
    let half = BlockRegion::len_for(8, 128, 16);
    assert!(region.data()[..half].iter().any(|&b| b != 0));
    assert!(region.data()[half..].iter().all(|&b| b == 0));
}

#[test]
fn region_sizes() {
    assert!(BlockRegion::valid_size(16, 128, 16));
    assert!(BlockRegion::valid_size(1, 1, 1));
    assert!(!BlockRegion::valid_size(0, 1, 1));
    assert!(!BlockRegion::valid_size(257, 1, 1));
    assert!(BlockRegion::decompress(0, 0, 0, 0, 1, 1, &[]).is_err());
    let region = BlockRegion::new(0, 0, 0, 2, 2, 2, vec![1; BlockRegion::len_for(2, 2, 2)]);
    // The right bytes for another size are refused.
    assert!(BlockRegion::decompress(0, 0, 0, 2, 2, 4, region.compressed()).is_err());
}
