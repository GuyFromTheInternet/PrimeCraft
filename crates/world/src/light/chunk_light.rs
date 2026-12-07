//! A chunk's light worked out on its own, with nothing loaded round it: what a worker does for a new chunk before the
//! level puts it beside its neighbours. Not a Java class: b1.7.3 gave a new chunk only `recalcHeightmap`'s sky light
//! straight down each column, and lit the rest as updates came by (see [`super::engine`]).
//!
//! The result is the fixed point of LightUpdate's rule ([`super::rules`]) inside the chunk, with every place outside
//! it dark. Light from the neighbours, and this chunk's light into them, crosses when the level runs its engine after
//! the chunk goes in ([`crate::level::Level::insert_chunk`]).
//!
//! It works on flat copies of the chunk's blocks and light in b1.7.3's layout (index `x << 11 | z << 7 | y`), spreading
//! light from the brightest places first (a bucket queue per level), so each place is settled once. Nothing here
//! touches a level, so any thread can light any chunk it owns.

use super::rules::{FACE_OFFSETS, rules};
use crate::chunk::LevelChunk;
use crate::chunk::data_layer::{DataLayer, SECTION_BYTES};
use crate::chunk::level_chunk::{FLAT_BLOCKS, SECTIONS};

/// How far a chunk's light has got ([`LevelChunk::light_state`]).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum LightState {
    /// Not worked out: the light is whatever the chunk code wrote (a new chunk's `recalcHeightmap`, straight down each
    /// column). The engine lights the chunk on its own when it next runs, then joins it to its neighbours.
    #[default]
    Unlit,
    /// Worked out for the chunk on its own, with nothing round it ([`light_chunk`]). Joining it to its neighbours can
    /// only raise light, on either side of each border.
    Alone,
    /// Joined to its neighbours at least once: settled light, saved light read back, or light the server sent. On
    /// joining it again both sides of every border are checked, as either may hold light the other no longer gives.
    Joined,
}

/// What one worker reuses from chunk to chunk. Its contents between calls mean nothing.
pub struct ChunkLightScratch {
    tiles: Box<[u8; FLAT_BLOCKS]>,
    light: Box<[u8; FLAT_BLOCKS]>,
    buckets: [Vec<u16>; 16],
}

impl Default for ChunkLightScratch {
    fn default() -> Self {
        Self::new()
    }
}

impl ChunkLightScratch {
    pub fn new() -> Self {
        ChunkLightScratch {
            tiles: vec![0u8; FLAT_BLOCKS].into_boxed_slice().try_into().expect("FLAT_BLOCKS bytes"),
            light: vec![0u8; FLAT_BLOCKS].into_boxed_slice().try_into().expect("FLAT_BLOCKS bytes"),
            buckets: Default::default(),
        }
    }
}

/// Flat index of chunk-local `(x, y, z)`.
#[inline]
const fn flat(x: usize, y: usize, z: usize) -> usize {
    x << 11 | z << 7 | y
}

/// Lights `chunk` on its own: sky light from its heightmap (unless the dimension has a ceiling, where b1.7.3 never
/// spread sky light and the chunk's sky light is left as it is), and block light from its emitters and faced lights.
/// The heightmap must be up to date ([`LevelChunk::recalc_heightmap_columns`] or `recalc_heightmap_only`). Marks the
/// chunk [`LightState::Alone`] and drops sections that hold only defaults.
pub fn light_chunk(chunk: &mut LevelChunk, has_ceiling: bool, scratch: &mut ChunkLightScratch) {
    load_tiles(chunk, &mut scratch.tiles);
    if !has_ceiling {
        sky(chunk, scratch);
        store(chunk, &scratch.light, true);
    }
    block(chunk, scratch);
    store(chunk, &scratch.light, false);
    chunk.light_state = LightState::Alone;
    chunk.compact();
}

fn load_tiles(chunk: &LevelChunk, tiles: &mut [u8; FLAT_BLOCKS]) {
    for s in 0..SECTIONS {
        match chunk.section(s) {
            Some(section) => {
                let blocks = section.blocks_bytes();
                for xz in 0..256usize {
                    let f = xz << 7 | s << 4;
                    tiles[f..f + 16].copy_from_slice(&blocks[xz << 4..(xz << 4) + 16]);
                }
            }
            None => {
                for xz in 0..256usize {
                    let f = xz << 7 | s << 4;
                    tiles[f..f + 16].fill(0);
                }
            }
        }
    }
}

/// Spreads the light in `scratch.light` from what is in the buckets, brightest first. A place in a bucket below its
/// light was raised after it went in and is skipped.
fn spread(scratch: &mut ChunkLightScratch) {
    let r = rules();
    let tiles = &scratch.tiles;
    let light = &mut scratch.light;
    for level in (2..16).rev() {
        while let Some(i) = scratch.buckets[level].pop() {
            let i = i as usize;
            if light[i] as usize != level {
                continue;
            }
            let (x, z, y) = (i >> 11, i >> 7 & 15, i & 127);
            for (dx, dy, dz) in FACE_OFFSETS {
                let (nx, ny, nz) = (x as i32 + dx, y as i32 + dy, z as i32 + dz);
                if !(0..16).contains(&nx) || !(0..128).contains(&ny) || !(0..16).contains(&nz) {
                    continue;
                }
                let j = flat(nx as usize, ny as usize, nz as usize);
                let t = tiles[j] as usize;
                if r.opaque[t] {
                    // A dark block stays dark; a block that emits already holds its own light, which nothing beside
                    // it can raise past the 0 it would get.
                    continue;
                }
                let candidate = level as i32 - r.attenuation[t] as i32;
                if candidate > light[j] as i32 {
                    light[j] = candidate as u8;
                    scratch.buckets[candidate as usize].push(j as u16);
                }
            }
        }
        scratch.buckets[level].clear();
    }
    scratch.buckets[1].clear();
    scratch.buckets[0].clear();
}

/// Sky light: 15 at and above each column's height, then spread from the places at that height and from the sides
/// of columns that stand higher than their neighbours.
fn sky(chunk: &LevelChunk, scratch: &mut ChunkLightScratch) {
    let light = &mut scratch.light;
    for x in 0..16usize {
        for z in 0..16usize {
            let h = (chunk.get_heightmap(x as i32, z as i32) as usize).min(128);
            let base = flat(x, 0, z);
            light[base..base + h].fill(0);
            light[base + h..base + 128].fill(15);
        }
    }
    for x in 0..16i32 {
        for z in 0..16i32 {
            let h = chunk.get_heightmap(x, z).min(128);
            let mut top = h + 1;
            for (dx, _, dz) in [FACE_OFFSETS[2], FACE_OFFSETS[3], FACE_OFFSETS[4], FACE_OFFSETS[5]] {
                let (nx, nz) = (x + dx, z + dz);
                if (0..16).contains(&nx) && (0..16).contains(&nz) {
                    top = top.max(chunk.get_heightmap(nx, nz));
                }
            }
            for y in h..top.min(128) {
                scratch.buckets[15].push(flat(x as usize, y as usize, z as usize) as u16);
            }
        }
    }
    spread(scratch);
}

/// Block light: each block's own light, and the glow of faced lights into the place in front of each glowing face.
fn block(chunk: &LevelChunk, scratch: &mut ChunkLightScratch) {
    let r = rules();
    scratch.light.fill(0);
    for i in 0..FLAT_BLOCKS {
        let t = scratch.tiles[i] as usize;
        let e = r.own_emission[t];
        if e > 0 {
            scratch.light[i] = e;
            scratch.buckets[e as usize].push(i as u16);
        }
    }
    for i in 0..FLAT_BLOCKS {
        let t = scratch.tiles[i];
        if !r.faced[t as usize] {
            continue;
        }
        let (x, z, y) = ((i >> 11) as i32, (i >> 7 & 15) as i32, (i & 127) as i32);
        let data = chunk.get_data(x, y, z);
        for (face, (dx, dy, dz)) in FACE_OFFSETS.into_iter().enumerate() {
            let glow = r.glow(t as i32, data, face);
            let (nx, ny, nz) = (x + dx, y + dy, z + dz);
            if glow == 0 || !(0..16).contains(&nx) || !(0..128).contains(&ny) || !(0..16).contains(&nz) {
                continue;
            }
            let j = flat(nx as usize, ny as usize, nz as usize);
            let nt = scratch.tiles[j] as usize;
            if r.opaque[nt] {
                continue;
            }
            let candidate = glow - r.attenuation[nt] as i32;
            if candidate > scratch.light[j] as i32 {
                scratch.light[j] = candidate as u8;
                scratch.buckets[candidate as usize].push(j as u16);
            }
        }
    }
    spread(scratch);
}

/// Writes one layer of flat light into the chunk's sections. A section the chunk does not keep is made only if the
/// light in it is not what a missing section answers.
fn store(chunk: &mut LevelChunk, light: &[u8; FLAT_BLOCKS], sky: bool) {
    let default = if sky { 15 } else { 0 };
    for s in 0..SECTIONS {
        let mut bytes = [0u8; SECTION_BYTES];
        let mut uniform = true;
        for xz in 0..256usize {
            let f = xz << 7 | s << 4;
            let column = &light[f..f + 16];
            for k in 0..8 {
                let (lo, hi) = (column[2 * k], column[2 * k + 1]);
                uniform &= lo == default && hi == default;
                bytes[(xz << 3) + k] = lo | hi << 4;
            }
        }
        if chunk.section(s).is_none() && uniform {
            continue;
        }
        let layer = DataLayer::from_bytes(&bytes);
        let section = chunk.section_mut(s);
        if sky {
            section.sky_light = layer;
        } else {
            section.block_light = layer;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::block as ids;
    use crate::light::LightLayer;
    use crate::light::rules::{LightView, rule_value};
    use pc_core::JavaRandom;

    /// One chunk at the origin with nothing round it.
    struct Alone<'a>(&'a LevelChunk);

    impl LightView for Alone<'_> {
        fn loaded(&self, x: i32, z: i32) -> bool {
            (0..16).contains(&x) && (0..16).contains(&z)
        }
        fn tile(&self, x: i32, y: i32, z: i32) -> i32 {
            if self.loaded(x, z) { self.0.get_tile(x, y, z) } else { 0 }
        }
        fn data(&self, x: i32, y: i32, z: i32) -> i32 {
            if self.loaded(x, z) { self.0.get_data(x, y, z) } else { 0 }
        }
        fn light(&self, sky: bool, x: i32, y: i32, z: i32) -> i32 {
            let layer = if sky { LightLayer::Sky } else { LightLayer::Block };
            if self.loaded(x, z) { self.0.get_brightness(layer, x, y, z) } else { 0 }
        }
        fn sky_lit(&self, x: i32, y: i32, z: i32) -> bool {
            self.loaded(x, z) && self.0.is_sky_lit(x, y, z)
        }
    }

    fn off_the_rule(chunk: &LevelChunk, sky: bool) -> usize {
        let view = Alone(chunk);
        let layer = if sky { LightLayer::Sky } else { LightLayer::Block };
        let mut n = 0;
        for x in 0..16 {
            for z in 0..16 {
                for y in 0..128 {
                    n += (rule_value(&view, sky, x, y, z) != chunk.get_brightness(layer, x, y, z)) as usize;
                }
            }
        }
        n
    }

    /// Ground with caves, overhangs, water, leaves, glass and lights, from `seed`.
    fn random_chunk(seed: i64) -> LevelChunk {
        let mut r = JavaRandom::new(seed);
        let tiles = [ids::ROCK, ids::GLASS, ids::LEAVES, ids::CALM_WATER, ids::ICE, ids::TORCH, ids::LIGHT_GEM];
        let mut blocks = vec![0u8; FLAT_BLOCKS];
        for x in 0..16 {
            for z in 0..16 {
                let ground = 40 + r.next_int_bounded(30) as usize;
                for y in 0..ground {
                    let cave = r.next_int_bounded(6) == 0;
                    blocks[flat(x, y, z)] = if cave { 0 } else { ids::ROCK as u8 };
                }
                for _ in 0..r.next_int_bounded(4) {
                    let y = r.next_int_bounded(128) as usize;
                    blocks[flat(x, y, z)] = tiles[r.next_int_bounded(tiles.len() as i32) as usize] as u8;
                }
            }
        }
        let mut chunk = LevelChunk::from_blocks(0, 0, &blocks);
        for i in 0..40 {
            let (x, y, z) = (r.next_int_bounded(16), 30 + r.next_int_bounded(60), r.next_int_bounded(16));
            let tile = if i % 2 == 0 { ids::FURNACE_LIT } else { ids::LIT_PUMPKIN };
            chunk.set_block_raw(x, y, z, tile);
            chunk.set_data_raw(x, y, z, r.next_int_bounded(6));
        }
        chunk.recalc_heightmap_only();
        chunk
    }

    #[test]
    fn a_chunk_lit_alone_is_on_the_rule_everywhere() {
        let mut scratch = ChunkLightScratch::new();
        for seed in 0..6 {
            let mut chunk = random_chunk(seed);
            light_chunk(&mut chunk, false, &mut scratch);
            assert_eq!(chunk.light_state, LightState::Alone);
            assert_eq!(off_the_rule(&chunk, true), 0, "sky light, seed {seed}");
            assert_eq!(off_the_rule(&chunk, false), 0, "block light, seed {seed}");
        }
    }

    #[test]
    fn a_torch_in_a_closed_room() {
        let mut blocks = vec![ids::ROCK as u8; FLAT_BLOCKS];
        for x in 4..9 {
            for y in 20..25 {
                for z in 4..9 {
                    blocks[flat(x, y, z)] = 0;
                }
            }
        }
        blocks[flat(6, 22, 6)] = ids::TORCH as u8;
        let mut chunk = LevelChunk::from_blocks(0, 0, &blocks);
        chunk.recalc_heightmap_only();
        light_chunk(&mut chunk, false, &mut ChunkLightScratch::new());
        for x in 0..16 {
            for y in 0..128 {
                for z in 0..16 {
                    let inside = (4..9).contains(&x) && (20..25).contains(&y) && (4..9).contains(&z);
                    let block = if inside { 14 - (x - 6i32).abs() - (y - 22i32).abs() - (z - 6i32).abs() } else { 0 };
                    assert_eq!(chunk.get_brightness(LightLayer::Block, x, y, z), block, "({x}, {y}, {z})");
                    if inside || y < 127 {
                        assert_eq!(chunk.get_brightness(LightLayer::Sky, x, y, z), 0, "({x}, {y}, {z})");
                    }
                }
            }
        }
    }

    #[test]
    fn under_a_ceiling_sky_light_is_left_alone() {
        let mut chunk = random_chunk(3);
        for x in 0..16 {
            for z in 0..16 {
                chunk.set_brightness_raw(LightLayer::Sky, x, 64, z, 7);
            }
        }
        let sky_before: Vec<i32> = (0..128).map(|y| chunk.get_brightness(LightLayer::Sky, 3, y, 5)).collect();
        light_chunk(&mut chunk, true, &mut ChunkLightScratch::new());
        let sky_after: Vec<i32> = (0..128).map(|y| chunk.get_brightness(LightLayer::Sky, 3, y, 5)).collect();
        assert_eq!(sky_before, sky_after);
        assert_eq!(off_the_rule(&chunk, false), 0);
    }
}
