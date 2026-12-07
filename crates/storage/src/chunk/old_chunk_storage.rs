//! A chunk's NBT, both ways, and the Alpha format that keeps one gzipped file per chunk (Java:
//! `world.level.chunk.storage.OldChunkStorage`).
//!
//! Java's static `load(level, tag)` and `save(chunk, level, tag)` are the chunk NBT every format shares. Here they are
//! split at the thread boundary:
//!
//! - **Load.** [`decode_chunk`] runs on the IO thread: it checks the root as the storages did, reads the arrays,
//!   drops unknown block ids (`fixTiles`), places the block entities and checks the entity tags. [`finish_load`] runs
//!   on the tick thread: it works out a missing heightmap and adds the entities to the level's arena. A chunk read
//!   with its light comes in [`LightState::Joined`], so the light engine does not light it again.
//! - **Save.** [`ChunkSnapshot::capture`] runs on the tick thread: it copies the sections and takes the entities' and
//!   block entities' NBT. [`ChunkSnapshot::to_tag`] runs on the IO thread and builds the compound in Java's put order.
//!
//! Where b1.7.3 read a damaged chunk and failed later, on first access, the decoder decides now:
//!
//! - `Blocks` of another length than 32768: the load fails (Java failed at the first block read).
//! - `Data` or `BlockLight` of another length: zeros (Java's `isValid` check meant this, but `getByteArray` never
//!   returns null, so it never fired).
//! - `SkyLight` or `HeightMap` of another length: zeros, and the heightmap and sky light are worked out again, which
//!   is what Java's check meant.
//! - A block entity outside the chunk: skipped with a warning (Java indexed another column, or threw).
//! - A chunk stored at another place: moved to the place asked for, as the log line says. Java's storages put the new
//!   position on the root tag instead of `Level`, so the move never happened.

use super::block_fixer;
use super::chunk_storage::{ChunkStorage, LoadQueue, LoadedChunk};
use crate::entities;
use crate::error::StorageError;
use crate::io_thread::{IoHandle, IoState, write_via_temp};
use pc_nbt::{CompoundTag, ListTag};
use pc_world::block_entity;
use pc_world::chunk::data_layer::{SECTION_BYTES, SECTION_NIBBLES};
use pc_world::chunk::level_chunk::{FLAT_BLOCKS, FLAT_NIBBLE_BYTES, SECTIONS};
use pc_world::chunk::{FlatChunk, LevelChunk, Section};
use pc_world::entity::entity_io;
use pc_world::level::Level;
use pc_world::light::LightState;
use std::path::{Path, PathBuf};

/// A chunk read from a save and decoded off the tick thread, waiting for [`finish_load`].
pub struct ChunkData {
    /// The chunk: blocks fixed, block entities placed, no entities yet.
    pub chunk: Box<LevelChunk>,
    /// The tags of the entities `EntityIO` can make, in file order.
    pub entities: Vec<CompoundTag>,
    /// The sky light or heightmap was missing: [`finish_load`] works them out (`recalcHeightmap`).
    pub recalc_heightmap: bool,
}

/// The checks `McRegionChunkStorage.load` and `OldChunkStorage.load(level, x, z)` make on a chunk file's root, then
/// `OldChunkStorage.load(level, tag)` and `fixTiles`: the chunk asked for at `x, z`, or `None` where Java skipped the
/// file with a message.
pub fn decode_chunk(root: &CompoundTag, x: i32, z: i32) -> Result<Option<ChunkData>, StorageError> {
    if !root.contains("Level") {
        tracing::warn!("Chunk file at {x},{z} is missing level data, skipping");
        return Ok(None);
    }
    let tag = root.try_get_compound("Level")?;
    if !tag.contains("Blocks") {
        tracing::warn!("Chunk file at {x},{z} is missing block data, skipping");
        return Ok(None);
    }
    let (stored_x, stored_z) = (tag.try_get_int("xPos")?, tag.try_get_int("zPos")?);
    if (stored_x, stored_z) != (x, z) {
        tracing::warn!(
            "Chunk file at {x},{z} is in the wrong location; relocating. (Expected {x}, {z}, got {stored_x}, {stored_z})"
        );
    }
    decode_level(tag, x, z).map(Some)
}

/// A nibble array as stored, or `None` (zeros) if it is not the right length.
fn nibbles(bytes: &[u8]) -> Option<&[u8; FLAT_NIBBLE_BYTES]> {
    bytes.try_into().ok()
}

/// The chunk the four flat arrays describe, as `LevelChunk::from_flat` builds it (missing nibble arrays are zeros).
/// Done here column by column, each column cut into its eight sections with no bounds checks, which takes a third of
/// the time `from_flat` takes; loading spends most of its time outside inflating here.
fn build_chunk(
    x: i32,
    z: i32,
    blocks: &[u8; FLAT_BLOCKS],
    layers: [Option<&[u8; FLAT_NIBBLE_BYTES]>; 3],
) -> LevelChunk {
    let mut section_blocks = Box::new([[0u8; SECTION_NIBBLES]; SECTIONS]);
    let mut section_layers = Box::new([[[0u8; SECTION_BYTES]; SECTIONS]; 3]);
    for (xz, column) in blocks.as_chunks::<128>().0.iter().enumerate() {
        for (s, part) in column.as_chunks::<16>().0.iter().enumerate() {
            section_blocks[s][xz * 16..xz * 16 + 16].copy_from_slice(part);
        }
    }
    for (layer, flat) in layers.into_iter().enumerate() {
        let Some(flat) = flat else { continue };
        for (xz, column) in flat.as_chunks::<64>().0.iter().enumerate() {
            for (s, part) in column.as_chunks::<8>().0.iter().enumerate() {
                section_layers[layer][s][xz * 8..xz * 8 + 8].copy_from_slice(part);
            }
        }
    }
    let mut chunk = LevelChunk::new(x, z);
    for s in 0..SECTIONS {
        let [data, sky, light] = [0, 1, 2].map(|layer| &section_layers[layer][s]);
        *chunk.section_mut(s) = Section::from_arrays(&section_blocks[s], data, sky, light);
    }
    // Drops the sections that hold only what a missing one answers, as from_flat does.
    chunk.compact();
    chunk
}

/// `OldChunkStorage.load(level, tag)` with the chunk at `x, z`, then `fixTiles`.
pub fn decode_level(tag: &CompoundTag, x: i32, z: i32) -> Result<ChunkData, StorageError> {
    let blocks = tag.try_get_byte_array("Blocks")?;
    if blocks.len() != FLAT_BLOCKS {
        return Err(StorageError::BadChunk { x, z, what: format!("Blocks holds {} bytes, not 32768", blocks.len()) });
    }
    let data = tag.try_get_byte_array("Data")?;
    let sky_light = tag.try_get_byte_array("SkyLight")?;
    let block_light = tag.try_get_byte_array("BlockLight")?;
    let heightmap = tag.try_get_byte_array("HeightMap")?;
    let terrain_populated = tag.try_get_boolean("TerrainPopulated")?;
    let recalc_heightmap = sky_light.len() != FLAT_NIBBLE_BYTES || heightmap.len() != 256;
    let mut fixed = Vec::new();
    let blocks: &[u8] = if block_fixer::is_fixed(blocks) {
        blocks
    } else {
        fixed.extend_from_slice(blocks);
        block_fixer::fix(&mut fixed);
        &fixed
    };
    let blocks = blocks.try_into().expect("checked above");
    let sky_light = if recalc_heightmap { None } else { nibbles(sky_light) };
    let mut chunk = Box::new(build_chunk(x, z, blocks, [nibbles(data), sky_light, nibbles(block_light)]));
    if !recalc_heightmap {
        chunk.heightmap.copy_from_slice(heightmap);
        // b1.7.3 kept the saved light as it was, so the light engine does not light this chunk again. Where the sky
        // light has to be worked out again, the chunk stays unlit, as a new one is, and the engine lights it.
        chunk.light_state = LightState::Joined;
    }
    chunk.terrain_populated = terrain_populated;

    let entity_tags = tag.try_get_list("Entities")?.try_compounds()?;
    let mut entities = Vec::with_capacity(entity_tags.len());
    for entity in entity_tags {
        if entities::check_entity_tag(entity)? {
            entities.push(entity.clone());
        }
    }
    // Java set lastSaveHadEntities for every tag, made into an entity or not.
    chunk.last_save_had_entities = !entity_tags.is_empty();

    for entity_tag in tag.try_get_list("TileEntities")?.try_compounds()? {
        let Some(entity) = block_entity::load_static(entity_tag) else { continue };
        // addTileEntity: the chunk-local place, with Java's int arithmetic.
        let b = entity.base();
        let (lx, ly, lz) = (b.x.wrapping_sub(x.wrapping_mul(16)), b.y, b.z.wrapping_sub(z.wrapping_mul(16)));
        if !(0..16).contains(&lx) || !(0..128).contains(&ly) || !(0..16).contains(&lz) {
            tracing::warn!("Chunk {x},{z}: skipped a {} outside it, at {},{},{}", entity.save_id(), b.x, b.y, b.z);
            continue;
        }
        // setTileEntity: placed if its block is an entity block, else dropped with Java's message.
        let _ = chunk.set_block_entity(lx, ly, lz, entity);
    }
    Ok(ChunkData { chunk, entities, recalc_heightmap })
}

/// The tick thread's end of a load: works out the heightmap if the file lacked it (`recalcHeightmap`, before the chunk
/// is in the level), then makes the entities, lists them in the chunk (`addEntity`) and puts them in the level's
/// arena. `Level::load_chunk` adds them to the level's list once the chunk cache has put the chunk in.
pub fn finish_load(level: &mut Level, data: ChunkData) -> Box<LevelChunk> {
    let ChunkData { mut chunk, entities, recalc_heightmap } = data;
    if recalc_heightmap {
        level.recalc_heightmap_detached(&mut chunk);
    }
    for tag in entities {
        if let Some(mut entity) = entity_io::load_static(&tag, level) {
            chunk.add_entity(entity.base_mut());
            level.entities.insert(entity);
        }
    }
    chunk
}

/// What `OldChunkStorage.save(chunk, level, tag)` reads from the chunk and the level, taken on the tick thread so that
/// the IO thread can build the NBT.
#[derive(Clone)]
pub struct ChunkSnapshot {
    pub x: i32,
    pub z: i32,
    /// `LastUpdate`: the level's time.
    pub last_update: i64,
    sections: [Option<Section>; SECTIONS],
    heightmap: [u8; 256],
    terrain_populated: bool,
    /// The saved entities' tags, by section, in list order.
    entities: Vec<CompoundTag>,
    /// The block entities' tags, in the chunk's map order.
    block_entities: Vec<CompoundTag>,
    /// `lastSaveHadEntities` as the save leaves it: whether any section listed an entity.
    pub had_entities: bool,
}

impl ChunkSnapshot {
    /// Takes the snapshot. The caller sets the chunk's `last_save_had_entities` to [`ChunkSnapshot::had_entities`], as
    /// Java's save did ([`ChunkStorage::save`] does).
    pub fn capture(level: &Level, chunk: &LevelChunk) -> Self {
        let mut had_entities = false;
        let mut entities = Vec::new();
        for ids in &chunk.entity_blocks {
            for &id in ids {
                had_entities = true;
                if let Some(tag) = level.entities.get(id).and_then(entities::save_entity) {
                    entities.push(tag);
                }
            }
        }
        let block_entities = chunk
            .block_entities
            .iter()
            .map(|(_, entity)| {
                let mut tag = CompoundTag::new();
                entity.save(&mut tag);
                tag
            })
            .collect();
        ChunkSnapshot {
            x: chunk.x,
            z: chunk.z,
            last_update: level.get_time(),
            sections: std::array::from_fn(|s| chunk.section(s).cloned()),
            heightmap: chunk.heightmap,
            terrain_populated: chunk.terrain_populated,
            entities,
            block_entities,
            had_entities,
        }
    }

    /// The four arrays in the flat layout (`LevelChunk::to_flat` on the copied sections).
    fn flatten(&self) -> FlatChunk {
        let mut flat = FlatChunk::zeroed();
        let default = Section::default();
        for (s, section) in self.sections.iter().enumerate() {
            let section = section.as_ref().unwrap_or(&default);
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

    /// The `Level` compound, in `OldChunkStorage.save`'s put order (which fixes its order on disk).
    pub fn level_tag(self) -> CompoundTag {
        let flat = self.flatten();
        let mut tag = CompoundTag::new();
        tag.put_int("xPos", self.x);
        tag.put_int("zPos", self.z);
        tag.put_long("LastUpdate", self.last_update);
        tag.put_byte_array("Blocks", flat.blocks);
        tag.put_byte_array("Data", flat.data);
        tag.put_byte_array("SkyLight", flat.sky_light);
        tag.put_byte_array("BlockLight", flat.block_light);
        tag.put_byte_array("HeightMap", self.heightmap.to_vec());
        tag.put_boolean("TerrainPopulated", self.terrain_populated);
        tag.put_list("Entities", ListTag::Compound(self.entities));
        tag.put_list("TileEntities", ListTag::Compound(self.block_entities));
        tag
    }

    /// The chunk file's root: an unnamed compound holding `Level`.
    pub fn to_tag(self) -> CompoundTag {
        let mut root = CompoundTag::new();
        root.put_compound("Level", self.level_tag());
        root
    }

    /// The uncompressed NBT a storage writes.
    pub fn to_nbt(self) -> Vec<u8> {
        let mut out = Vec::with_capacity(FLAT_BLOCKS * 2 + 4096);
        pc_nbt::write_to("", &self.to_tag(), &mut out).expect("chunk NBT has no strings too long to write");
        out
    }
}

/// `Integer.toString(i, 36)`.
pub fn to_base36(i: i32) -> String {
    let mut n = (i as i64).unsigned_abs();
    let mut digits = Vec::new();
    loop {
        digits.push(b"0123456789abcdefghijklmnopqrstuvwxyz"[(n % 36) as usize]);
        n /= 36;
        if n == 0 {
            break;
        }
    }
    if i < 0 {
        digits.push(b'-');
    }
    digits.reverse();
    String::from_utf8(digits).expect("ascii")
}

/// `OldChunkStorage.getFile(x, z)`: `<x & 63>/<z & 63>/c.<x>.<z>.dat` in base 36 under `dir`. With `create`, missing
/// folders are made (even to read, as in Java); without, a missing folder or file gives `None`.
pub fn old_chunk_file(dir: &Path, x: i32, z: i32, create: bool) -> Option<PathBuf> {
    let name = format!("c.{}.{}.dat", to_base36(x), to_base36(z));
    let mut file = dir.join(to_base36(x & 63));
    for sub in [None, Some(to_base36(z & 63))] {
        if let Some(sub) = sub {
            file = file.join(sub);
        }
        if !file.exists() {
            if !create {
                return None;
            }
            let _ = std::fs::create_dir(&file);
        }
    }
    let file = file.join(name);
    (file.exists() || create).then_some(file)
}

/// `OldChunkStorage`: b1.7.3's Alpha format, which the "Old Format" storage source still selects.
pub struct OldChunkStorage {
    dir: PathBuf,
    create: bool,
    io: IoHandle,
    loads: LoadQueue,
}

impl OldChunkStorage {
    /// `new OldChunkStorage(dir, create)`, doing its IO through `io`.
    pub fn new(dir: impl Into<PathBuf>, create: bool, io: IoHandle) -> Self {
        OldChunkStorage { dir: dir.into(), create, io, loads: LoadQueue::new() }
    }

    /// The load half on the IO thread. Java caught every exception here, printed it and returned null.
    fn read_on_io(dir: &Path, create: bool, x: i32, z: i32) -> Option<ChunkData> {
        let file = old_chunk_file(dir, x, z, create)?;
        if !file.exists() {
            return None;
        }
        let read = std::fs::read(&file)
            .map_err(StorageError::from)
            .and_then(|bytes| Ok(pc_nbt::read_compressed(&bytes)?))
            .and_then(|(_, root)| decode_chunk(&root, x, z));
        match read {
            Ok(data) => data,
            Err(e) => {
                tracing::error!("{}: {e}", file.display());
                None
            }
        }
    }

    /// The save half on the IO thread: `tmp_chunk.dat`, then swapped in, with the size on disk kept.
    fn write_on_io(state: &mut IoState, dir: &Path, create: bool, snapshot: ChunkSnapshot) {
        if !state.may_write() {
            return;
        }
        let (x, z) = (snapshot.x, snapshot.z);
        let Some(file) = old_chunk_file(dir, x, z, create) else {
            tracing::error!("chunk {x},{z}: no file to save it in under {}", dir.display());
            return;
        };
        if let Ok(meta) = std::fs::metadata(&file) {
            state.add_size(-(meta.len() as i64));
        }
        let result = pc_nbt::write_compressed("", &snapshot.to_tag())
            .map_err(StorageError::from)
            .and_then(|bytes| Ok(write_via_temp(&dir.join("tmp_chunk.dat"), &file, &bytes)?));
        match result {
            Ok(()) => state.add_size(std::fs::metadata(&file).map_or(0, |m| m.len() as i64)),
            Err(e) => tracing::error!("{}: {e}", file.display()),
        }
    }
}

impl ChunkStorage for OldChunkStorage {
    fn read(&mut self, x: i32, z: i32) -> Result<Option<ChunkData>, StorageError> {
        let (dir, create) = (self.dir.clone(), self.create);
        self.io.call(move |_| Self::read_on_io(&dir, create, x, z))
    }

    fn request_load(&mut self, x: i32, z: i32) {
        let (dir, create, tx) = (self.dir.clone(), self.create, self.loads.tx.clone());
        self.io.submit(move |_| {
            let _ = tx.send(LoadedChunk { x, z, result: Ok(Self::read_on_io(&dir, create, x, z)) });
        });
    }

    fn take_loaded(&mut self) -> Vec<LoadedChunk> {
        self.loads.take()
    }

    fn conflict(&self) -> Result<(), StorageError> {
        self.io.conflict()
    }

    fn save_snapshot(&mut self, snapshot: ChunkSnapshot) -> Result<(), StorageError> {
        self.io.conflict()?;
        let (dir, create) = (self.dir.clone(), self.create);
        self.io.submit(move |state| Self::write_on_io(state, &dir, create, snapshot));
        Ok(())
    }

    fn flush(&mut self) {
        self.io.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base36_as_java() {
        assert_eq!(to_base36(0), "0");
        assert_eq!(to_base36(35), "z");
        assert_eq!(to_base36(36), "10");
        assert_eq!(to_base36(-1), "-1");
        assert_eq!(to_base36(-37), "-11");
        assert_eq!(to_base36(i32::MIN), "-zik0zk");
        assert_eq!(to_base36(i32::MAX), "zik0zj");
        // Chunk -1's folder is named for -1 & 63.
        assert_eq!(to_base36(63), "1r");
    }
}
