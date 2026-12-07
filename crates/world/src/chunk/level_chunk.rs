//! `world.level.chunk.LevelChunk`: a 16 × 128 × 16 column of the world, kept as eight 16³ [`Section`]s, with its
//! heightmap, block entities, the ids of the entities in each section, and its save flags.
//!
//! # The design, for WP08, WP10 and WP11
//!
//! - **Sections.** b1.7.3 kept four arrays per chunk (blocks, data, sky light, block light) indexed
//!   `x << 11 | z << 7 | y`. Here each section keeps the same four in the same layout cut to sixteen layers
//!   (`x << 8 | z << 4 | (y & 15)`). A section that is all air with data and block light 0 and sky light 15 is not
//!   kept; a layer of one value takes no memory ([`Section`], [`DataLayer`]). [`LevelChunk::from_flat`] and
//!   [`LevelChunk::to_flat`] convert to and from the flat arrays, which saving (WP10) and the network (WP12) use.
//! - **What touches the level is the level's.** Java's `setTile`, `setTileAndData`, `setData`, `recalcHeight`,
//!   `lightGaps`, `getTileEntity` and `load` called back into the level (block reactions, light updates, listeners)
//!   while working on the chunk. The chunk cannot do that here, since the level owns it; those methods live on
//!   [`crate::level::Level`] and work on the chunk through the plain accessors below, in Java's order.
//! - **Entities** are listed per section by [`EntityId`]; the entities themselves live in the level's arena.
//! - **Block entities** are owned here, in Java's `HashMap` order ([`TilePosMap`]).
//! - **Random ticks.** PrimeCraft's `tickingCounts`/`tickingBits` (which blocks tick at random, kept by `setTile`) are
//!   the random-tick fast path, WP11's (E4); a section is the natural place for them.

use super::data_layer::{DataLayer, SECTION_BYTES, SECTION_NIBBLES};
use super::section::Section;
use super::tile_pos_map::TilePosMap;
use crate::block::blocks;
use crate::block_entity::BlockEntity;
use crate::entity::EntityBase;
use crate::light::{LightLayer, LightState};
use pc_core::pos::BlockPos;
use pc_core::{EntityId, JavaRandom, mth};

/// Height of the world.
pub const HEIGHT: i32 = 128;
/// Sections in a chunk.
pub const SECTIONS: usize = 8;
/// Blocks in a chunk, and the length of the flat block array.
pub const FLAT_BLOCKS: usize = 16 * 16 * 128;
/// Bytes of a flat nibble array.
pub const FLAT_NIBBLE_BYTES: usize = FLAT_BLOCKS / 2;

/// A chunk's four arrays in b1.7.3's flat layout (index `x << 11 | z << 7 | y`, even index in the low nibble).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlatChunk {
    pub blocks: Vec<u8>,
    pub data: Vec<u8>,
    pub sky_light: Vec<u8>,
    pub block_light: Vec<u8>,
}

impl FlatChunk {
    /// All zero, as Java's `new LevelChunk(level, blocks, x, z)` made its three layers.
    pub fn zeroed() -> Self {
        FlatChunk {
            blocks: vec![0; FLAT_BLOCKS],
            data: vec![0; FLAT_NIBBLE_BYTES],
            sky_light: vec![0; FLAT_NIBBLE_BYTES],
            block_light: vec![0; FLAT_NIBBLE_BYTES],
        }
    }
}

/// See the module docs.
pub struct LevelChunk {
    pub x: i32,
    pub z: i32,
    sections: [Option<Box<Section>>; SECTIONS],
    /// The lowest y above which every block lets light through (`lightBlock` 0), per column at `z << 4 | x`.
    pub heightmap: [u8; 256],
    pub min_height: i32,
    /// `tileEntities`, by chunk-local place.
    pub block_entities: TilePosMap<Box<dyn BlockEntity>>,
    /// `entityBlocks`: the entities in each section, in the order they came.
    pub entity_blocks: [Vec<EntityId>; SECTIONS],
    pub loaded: bool,
    pub terrain_populated: bool,
    pub unsaved: bool,
    pub dont_save: bool,
    pub last_save_had_entities: bool,
    pub last_save_time: i64,
    /// PrimeCraft: how many chunks of the 5 × 5 square round this one are loaded, kept by the chunk cache (WP11).
    pub loaded_around: i32,
    /// How far the light engine has got with this chunk's light (WP08). A chunk read with its saved light, or sent
    /// with its light, is [`LightState::Joined`]; a new one is [`LightState::Unlit`] until a worker or the engine
    /// lights it.
    pub light_state: LightState,
}

impl LevelChunk {
    /// `new LevelChunk(level, blocks, x, z)` with all-air blocks: data, sky light and block light all 0.
    pub fn new(x: i32, z: i32) -> Self {
        let mut chunk = Self::empty_at(x, z);
        for s in &mut chunk.sections {
            *s = Some(Box::new(Section::new(0)));
        }
        chunk
    }

    /// A chunk with no sections: what a chunk without sections answers (air, sky light 15).
    fn empty_at(x: i32, z: i32) -> Self {
        LevelChunk {
            x,
            z,
            sections: Default::default(),
            heightmap: [0; 256],
            min_height: 0,
            block_entities: TilePosMap::new(),
            entity_blocks: Default::default(),
            loaded: false,
            terrain_populated: false,
            unsaved: false,
            dont_save: false,
            last_save_had_entities: false,
            last_save_time: 0,
            loaded_around: 0,
            light_state: LightState::Unlit,
        }
    }

    /// `new LevelChunk(level, blocks, x, z)`: these blocks, with data, sky light and block light all 0.
    pub fn from_blocks(x: i32, z: i32, blocks: &[u8]) -> Self {
        let mut flat = FlatChunk::zeroed();
        flat.blocks.copy_from_slice(blocks);
        Self::from_flat(x, z, &flat)
    }

    /// A chunk from the flat arrays. Sections that hold only what a missing section answers are not kept.
    pub fn from_flat(x: i32, z: i32, flat: &FlatChunk) -> Self {
        assert_eq!(flat.blocks.len(), FLAT_BLOCKS);
        let mut chunk = Self::empty_at(x, z);
        for s in 0..SECTIONS {
            let mut blocks = [0u8; SECTION_NIBBLES];
            let mut data = [0u8; SECTION_BYTES];
            let mut sky = [0u8; SECTION_BYTES];
            let mut block = [0u8; SECTION_BYTES];
            for xz in 0..256usize {
                let flat_start = xz << 7 | s << 4;
                let section_start = xz << 4;
                blocks[section_start..section_start + 16].copy_from_slice(&flat.blocks[flat_start..flat_start + 16]);
                let (fs, ss) = (flat_start >> 1, section_start >> 1);
                data[ss..ss + 8].copy_from_slice(&flat.data[fs..fs + 8]);
                sky[ss..ss + 8].copy_from_slice(&flat.sky_light[fs..fs + 8]);
                block[ss..ss + 8].copy_from_slice(&flat.block_light[fs..fs + 8]);
            }
            let section = Section::from_arrays(&blocks, &data, &sky, &block);
            if !section.is_default() {
                chunk.sections[s] = Some(Box::new(section));
            }
        }
        chunk
    }

    /// The four arrays in the flat layout.
    pub fn to_flat(&self) -> FlatChunk {
        let mut flat = FlatChunk::zeroed();
        for s in 0..SECTIONS {
            let default = Section::default();
            let section = self.sections[s].as_deref().unwrap_or(&default);
            let blocks = section.blocks_bytes();
            let data = section.data.to_bytes();
            let sky = section.sky_light.to_bytes();
            let block = section.block_light.to_bytes();
            for xz in 0..256usize {
                let flat_start = xz << 7 | s << 4;
                let section_start = xz << 4;
                flat.blocks[flat_start..flat_start + 16].copy_from_slice(&blocks[section_start..section_start + 16]);
                let (fs, ss) = (flat_start >> 1, section_start >> 1);
                flat.data[fs..fs + 8].copy_from_slice(&data[ss..ss + 8]);
                flat.sky_light[fs..fs + 8].copy_from_slice(&sky[ss..ss + 8]);
                flat.block_light[fs..fs + 8].copy_from_slice(&block[ss..ss + 8]);
            }
        }
        flat
    }

    pub fn is_at(&self, x: i32, z: i32) -> bool {
        x == self.x && z == self.z
    }

    /// Section `s` (0-7), if kept.
    #[inline]
    pub fn section(&self, s: usize) -> Option<&Section> {
        self.sections[s].as_deref()
    }

    /// Section `s`, made (empty, sky light 15) if it was not kept.
    #[inline]
    pub fn section_mut(&mut self, s: usize) -> &mut Section {
        self.sections[s].get_or_insert_with(Default::default)
    }

    /// Drops what holds one value everywhere, and sections that hold only what a missing section answers.
    pub fn compact(&mut self) {
        for s in &mut self.sections {
            if let Some(section) = s {
                section.compact();
                if section.is_default() {
                    *s = None;
                }
            }
        }
    }

    // ---- Blocks and data --------------------------------------------------------------------------------------------

    /// The block at chunk-local `(x, y, z)`, 0-255. `y` must be 0-127.
    #[inline]
    pub fn get_tile(&self, x: i32, y: i32, z: i32) -> i32 {
        match &self.sections[(y >> 4) as usize] {
            Some(s) => s.get_block(x, y, z),
            None => 0,
        }
    }

    #[inline]
    pub fn get_data(&self, x: i32, y: i32, z: i32) -> i32 {
        match &self.sections[(y >> 4) as usize] {
            Some(s) => s.data.get(x, y, z),
            None => 0,
        }
    }

    /// Writes the block byte and returns the old block, with no other effect. The level's `set_tile` calls this.
    #[inline]
    pub fn set_block_raw(&mut self, x: i32, y: i32, z: i32, tile: i32) -> i32 {
        if tile as u8 == 0 && self.sections[(y >> 4) as usize].is_none() {
            return 0;
        }
        self.section_mut((y >> 4) as usize).set_block(x, y, z, tile)
    }

    /// Writes the data nibble, with no other effect.
    #[inline]
    pub fn set_data_raw(&mut self, x: i32, y: i32, z: i32, val: i32) {
        if val & 15 == 0 && self.sections[(y >> 4) as usize].is_none() {
            return;
        }
        self.section_mut((y >> 4) as usize).data.set(x, y, z, val);
    }

    // ---- Heightmap ------------------------------------------------------------------------------------------------

    #[inline]
    pub fn get_heightmap(&self, x: i32, z: i32) -> i32 {
        self.heightmap[(z << 4 | x) as usize] as i32
    }

    /// The first y, going down from `y`, under which a block takes light away: Java's
    /// `while (y > 0 && lightBlock[blocks[p + y - 1]] == 0) y--`.
    #[inline]
    pub fn drop_to_light_block(&self, x: i32, mut y: i32, z: i32) -> i32 {
        let light_block = &blocks().light_block;
        while y > 0 && light_block[self.get_tile(x, y - 1, z) as usize] == 0 {
            y -= 1;
        }
        y
    }

    /// `recalcBlockLights`: empty in b1.7.3, kept so the code that calls it ports line for line.
    pub fn recalc_block_lights(&mut self) {}

    /// `lightLava`: empty in b1.7.3, kept so the code that calls it ports line for line.
    pub fn light_lava(&mut self) {}

    /// `recalcHeightmapOnly`: the heightmap and the lowest height, from the blocks.
    pub fn recalc_heightmap_only(&mut self) {
        let mut min = 127;
        for x in 0..16 {
            for z in 0..16 {
                let y = self.drop_to_light_block(x, 127, z);
                self.heightmap[(z << 4 | x) as usize] = y as u8;
                if y < min {
                    min = y;
                }
            }
        }
        self.min_height = min;
        self.unsaved = true;
    }

    /// The part of `recalcHeightmap` that stays in the chunk: the heightmap, the lowest height, and (under an open
    /// sky) sky light from the top down, 15 less what each block takes, until none is left. The level's
    /// [`crate::level::Level::recalc_heightmap`] then lights the gaps round each column and marks it unsaved.
    pub fn recalc_heightmap_columns(&mut self, has_ceiling: bool) {
        let light_block = &blocks().light_block;
        let mut min = 127;
        for x in 0..16 {
            for z in 0..16 {
                let y = self.drop_to_light_block(x, 127, z);
                self.heightmap[(z << 4 | x) as usize] = y as u8;
                if y < min {
                    min = y;
                }
                if !has_ceiling {
                    let mut br = 15;
                    let mut yy = 127;
                    loop {
                        br -= light_block[self.get_tile(x, yy, z) as usize];
                        if br > 0 {
                            self.set_brightness_raw(LightLayer::Sky, x, yy, z, br);
                        }
                        yy -= 1;
                        if yy <= 0 || br <= 0 {
                            break;
                        }
                    }
                }
            }
        }
        self.min_height = min;
    }

    /// The lowest height in the heightmap.
    pub fn lowest_height(&self) -> i32 {
        let mut min = 127;
        for &h in &self.heightmap {
            if (h as i32) < min {
                min = h as i32;
            }
        }
        min
    }

    // ---- Light ----------------------------------------------------------------------------------------------------

    /// `getBrightness(layer, x, y, z)`.
    #[inline]
    pub fn get_brightness(&self, layer: LightLayer, x: i32, y: i32, z: i32) -> i32 {
        match &self.sections[(y >> 4) as usize] {
            Some(s) => s.light(layer).get(x, y, z),
            None => match layer {
                LightLayer::Sky => super::section::DEFAULT_SKY_LIGHT as i32,
                LightLayer::Block => 0,
            },
        }
    }

    /// `setBrightness`: also marks the chunk unsaved.
    pub fn set_brightness(&mut self, layer: LightLayer, x: i32, y: i32, z: i32, brightness: i32) {
        self.unsaved = true;
        self.set_brightness_raw(layer, x, y, z, brightness);
    }

    /// Writes a light nibble, with no other effect.
    #[inline]
    pub fn set_brightness_raw(&mut self, layer: LightLayer, x: i32, y: i32, z: i32, brightness: i32) {
        let s = (y >> 4) as usize;
        if self.sections[s].is_none() {
            let default = match layer {
                LightLayer::Sky => super::section::DEFAULT_SKY_LIGHT as i32,
                LightLayer::Block => 0,
            };
            if brightness & 15 == default {
                return;
            }
        }
        self.section_mut(s).light_mut(layer).set(x, y, z, brightness);
    }

    /// `getRawBrightness`: sky light less `sky_dampen`, or block light if that is more. (Java also set the static
    /// `LevelChunk.touchedSky` when the sky light was above 0; that is the renderer's, WP14.)
    #[inline]
    pub fn get_raw_brightness(&self, x: i32, y: i32, z: i32, sky_dampen: i32) -> i32 {
        let mut light = self.get_brightness(LightLayer::Sky, x, y, z);
        light -= sky_dampen;
        let block = self.get_brightness(LightLayer::Block, x, y, z);
        if block > light {
            light = block;
        }
        light
    }

    /// Whether `(x, y, z)` is at or above the column's height.
    #[inline]
    pub fn is_sky_lit(&self, x: i32, y: i32, z: i32) -> bool {
        y >= self.heightmap[(z << 4 | x) as usize] as i32
    }

    // ---- Entities -------------------------------------------------------------------------------------------------

    /// `addEntity`: lists the entity in the section its y is in (clamped to 0-7) and records that on the entity.
    pub fn add_entity(&mut self, e: &mut EntityBase) {
        self.last_save_had_entities = true;
        let xc = mth::floor_f64(e.x / 16.0);
        let zc = mth::floor_f64(e.z / 16.0);
        if xc != self.x || zc != self.z {
            tracing::warn!("Wrong location! entity {:?} at ({}, {}) in chunk ({}, {})", e.id, xc, zc, self.x, self.z);
        }
        let yc = mth::floor_f64(e.y / 16.0).clamp(0, SECTIONS as i32 - 1);
        e.in_chunk = true;
        e.x_chunk = self.x;
        e.y_chunk = yc;
        e.z_chunk = self.z;
        self.entity_blocks[yc as usize].push(e.id);
    }

    /// `removeEntity(e, yc)`: takes the entity off section `yc` (clamped to 0-7). Java's `List.remove` took the first
    /// match.
    pub fn remove_entity(&mut self, id: EntityId, yc: i32) {
        let yc = yc.clamp(0, SECTIONS as i32 - 1) as usize;
        if let Some(i) = self.entity_blocks[yc].iter().position(|&e| e == id) {
            self.entity_blocks[yc].remove(i);
        }
    }

    /// The sections `getEntities` looks in for a box from `y0` to `y1`: 2 blocks beyond it, clamped.
    pub fn entity_sections_for(y0: f64, y1: f64) -> std::ops::RangeInclusive<usize> {
        let yc0 = mth::floor_f64((y0 - 2.0) / 16.0).max(0);
        let yc1 = mth::floor_f64((y1 + 2.0) / 16.0).min(SECTIONS as i32 - 1);
        if yc1 < yc0 {
            #[allow(clippy::reversed_empty_ranges)]
            return 1..=0;
        }
        yc0 as usize..=yc1 as usize
    }

    // ---- Block entities -------------------------------------------------------------------------------------------

    /// The block entity at chunk-local `(x, y, z)`, unless it is removed. Java's `getTileEntity` also made a missing
    /// one for an entity block; the level's `get_tile_entity_mut` does that.
    pub fn get_block_entity(&self, x: i32, y: i32, z: i32) -> Option<&dyn BlockEntity> {
        self.block_entities.get(BlockPos::new(x, y, z)).map(|b| &**b).filter(|b| !b.is_removed())
    }

    pub fn get_block_entity_mut(&mut self, x: i32, y: i32, z: i32) -> Option<&mut (dyn BlockEntity + 'static)> {
        self.block_entities.get_mut(BlockPos::new(x, y, z)).map(|b| &mut **b).filter(|b| !b.is_removed())
    }

    /// `setTileEntity(x, y, z, te)`: places it here, with its world position, if the block is an entity block. Gives
    /// back what it replaced, or the block entity itself if it was not placed.
    pub fn set_block_entity(
        &mut self,
        x: i32,
        y: i32,
        z: i32,
        mut entity: Box<dyn BlockEntity>,
    ) -> Result<Option<Box<dyn BlockEntity>>, Box<dyn BlockEntity>> {
        {
            let base = entity.base_mut();
            base.x = self.x * 16 + x;
            base.y = y;
            base.z = self.z * 16 + z;
        }
        let t = self.get_tile(x, y, z);
        if t != 0 && blocks().is_entity_tile[t as usize] {
            entity.clear_removed();
            Ok(self.block_entities.insert(BlockPos::new(x, y, z), entity))
        } else {
            tracing::warn!("Attempted to place a tile entity where there was no entity tile!");
            Err(entity)
        }
    }

    /// `removeTileEntity`: only while loaded, as in Java. Marks it removed and returns it.
    pub fn remove_block_entity(&mut self, x: i32, y: i32, z: i32) -> Option<Box<dyn BlockEntity>> {
        if !self.loaded {
            return None;
        }
        let mut entity = self.block_entities.remove(BlockPos::new(x, y, z))?;
        entity.set_removed();
        Some(entity)
    }

    // ---- Saving and the rest --------------------------------------------------------------------------------------

    pub fn mark_unsaved(&mut self) {
        self.unsaved = true;
    }

    /// `shouldSave(force)`, with the level's tick time.
    pub fn should_save(&self, force: bool, tick_time: i64) -> bool {
        if self.dont_save {
            return false;
        }
        if force {
            if self.last_save_had_entities && tick_time != self.last_save_time {
                return true;
            }
        } else if self.last_save_had_entities && tick_time >= self.last_save_time + 600 {
            return true;
        }
        self.unsaved
    }

    /// `getRandom(l)`: the chunk's random for population, from the level seed. The int products wrap as in Java.
    pub fn get_random(&self, seed: i64, l: i64) -> JavaRandom {
        chunk_random(seed, self.x, self.z, l)
    }

    /// `isEmpty()`: false for a real chunk.
    pub fn is_empty(&self) -> bool {
        false
    }

    /// `setBlocksAndData`: copies a box of blocks, then data, block light and sky light, from `data` at `p`, as the
    /// network sends them, and returns where it stopped. The heightmap is redone after the blocks.
    pub fn set_blocks_and_data(
        &mut self,
        data: &[u8],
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
                    self.set_block_raw(x, y, z, data[p] as i32);
                    p += 1;
                }
            }
        }
        self.recalc_heightmap_only();
        let len = ((y1 - y0) / 2) as usize;
        for layer in 0..3 {
            for x in x0..x1 {
                for z in z0..z1 {
                    let y_start = y0 & !1;
                    for k in 0..len {
                        let byte = data[p + k];
                        let y = y_start + 2 * k as i32;
                        self.set_nibble_pair(layer, x, y, z, byte);
                    }
                    p += len;
                }
            }
        }
        p
    }

    /// Writes one flat-layout byte: the nibbles at `y` (low) and `y + 1` (high) of layer 0 data, 1 block light, 2 sky
    /// light.
    fn set_nibble_pair(&mut self, layer: usize, x: i32, y: i32, z: i32, byte: u8) {
        for (dy, v) in [(0, byte & 15), (1, byte >> 4)] {
            match layer {
                0 => self.set_data_raw(x, y + dy, z, v as i32),
                1 => self.set_brightness_raw(LightLayer::Block, x, y + dy, z, v as i32),
                _ => self.set_brightness_raw(LightLayer::Sky, x, y + dy, z, v as i32),
            }
        }
    }

    /// The light layer of section `s`, if kept.
    pub fn light_layer(&self, s: usize, layer: LightLayer) -> Option<&DataLayer> {
        self.sections[s].as_deref().map(|section| section.light(layer))
    }
}

/// `LevelChunk.getRandom`: `new Random(seed + x * x * 4987142 + x * 5947611 + z * z * 4392871L + z * 389711 ^ l)`,
/// with Java's int and long arithmetic.
pub fn chunk_random(seed: i64, x: i32, z: i32, l: i64) -> JavaRandom {
    let a = x.wrapping_mul(x).wrapping_mul(4987142) as i64;
    let b = x.wrapping_mul(5947611) as i64;
    let c = (z.wrapping_mul(z) as i64).wrapping_mul(4392871);
    let d = z.wrapping_mul(389711) as i64;
    JavaRandom::new(seed.wrapping_add(a).wrapping_add(b).wrapping_add(c).wrapping_add(d) ^ l)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_and_get_in_every_section() {
        let mut chunk = LevelChunk::new(3, -4);
        for y in 0..128 {
            let (x, z) = (y % 16, (y * 7) % 16);
            chunk.set_block_raw(x, y, z, 1 + y % 200);
            chunk.set_data_raw(x, y, z, y % 16);
            chunk.set_brightness(LightLayer::Block, x, y, z, (y + 3) % 16);
            chunk.set_brightness(LightLayer::Sky, x, y, z, (y + 5) % 16);
        }
        for y in 0..128 {
            let (x, z) = (y % 16, (y * 7) % 16);
            assert_eq!(chunk.get_tile(x, y, z), 1 + y % 200);
            assert_eq!(chunk.get_data(x, y, z), y % 16);
            assert_eq!(chunk.get_brightness(LightLayer::Block, x, y, z), (y + 3) % 16);
            assert_eq!(chunk.get_brightness(LightLayer::Sky, x, y, z), (y + 5) % 16);
            assert_eq!(chunk.get_tile((x + 1) % 16, y, z), 0);
        }
        // Bytes wrap as Java's (byte) cast does.
        chunk.set_block_raw(0, 0, 0, 300);
        assert_eq!(chunk.get_tile(0, 0, 0), 300 & 255);
    }

    #[test]
    fn flat_round_trip() {
        let mut random = JavaRandom::new(7);
        let mut flat = FlatChunk::zeroed();
        for i in 0..FLAT_BLOCKS {
            // Sparse, so some sections end up empty and dropped.
            if i & 127 < 40 {
                flat.blocks[i] = random.next_int_bounded(256) as u8;
            }
        }
        for i in 0..FLAT_NIBBLE_BYTES {
            flat.data[i] = random.next_int_bounded(256) as u8;
            flat.block_light[i] = if i & 63 < 20 { random.next_int_bounded(256) as u8 } else { 0 };
            flat.sky_light[i] = if i & 63 < 20 { random.next_int_bounded(256) as u8 } else { 0xFF };
        }
        // Data above the blocks is zero, so the top sections are default and not kept.
        for i in 0..FLAT_NIBBLE_BYTES {
            if i & 63 >= 20 {
                flat.data[i] = 0;
            }
        }
        let chunk = LevelChunk::from_flat(0, 0, &flat);
        assert!(chunk.section(7).is_none());
        assert_eq!(chunk.to_flat(), flat);
        for (x, y, z) in [(0, 0, 0), (15, 127, 15), (3, 39, 12), (9, 40, 1)] {
            assert_eq!(chunk.get_tile(x, y, z), flat.blocks[(x << 11 | z << 7 | y) as usize] as i32);
        }
    }

    #[test]
    fn random_is_javas_formula() {
        let mut a = chunk_random(12345, -3, 7, 99);
        let seed = (12345i64
            + (-3i32 * -3 * 4987142) as i64
            + (-3i32 * 5947611) as i64
            + (7 * 7) as i64 * 4392871
            + (7 * 389711) as i64)
            ^ 99;
        let mut b = JavaRandom::new(seed);
        assert_eq!(a.next_long(), b.next_long());
    }
}
