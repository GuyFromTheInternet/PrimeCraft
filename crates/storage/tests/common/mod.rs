//! Helpers the WP10 tests share: scratch folders, copies of the checked-in worlds, CRCs as the Java reference prints
//! them, a saved data that keeps its tag, the dump `tools/java-ref/StorageRef.java` prints, and what b1.7.3 keeps of a
//! chunk when it loads it.

#![allow(dead_code)]

use pc_core::pos::BlockPos;
use pc_nbt::{CompoundTag, ListTag};
use pc_storage::chunk::block_fixer;
use pc_storage::entities::{check_entity_tag, save_entity};
use pc_storage::{IoMode, LevelStorage, McRegionLevelStorageSource, RegionFile, SavedDataStorage};
use pc_world::block::blocks;
use pc_world::chunk::TilePosMap;
use pc_world::dimension::DimensionKind;
use pc_world::level::{Level, LevelInfo};
use pc_world::saved_data::{SavedData, SavedDataBase};
use std::any::Any;
use std::path::{Path, PathBuf};

pub const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data");

/// An empty folder under the test target's scratch space.
pub fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wp10").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

pub fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let path = entry.path();
        let target = to.join(entry.file_name());
        if path.is_dir() {
            copy_tree(&path, &target);
        } else {
            std::fs::copy(&path, &target).unwrap();
        }
    }
}

/// A copy of a checked-in world, as `<base>/<id>`; returns the base.
pub fn world_copy(world: &str, name: &str) -> PathBuf {
    let base = scratch(name);
    copy_tree(&Path::new(DATA).join("worlds").join(world), &base.join(world));
    base
}

/// `Long.toHexString(crc32)`.
pub fn crc(bytes: &[u8]) -> String {
    let mut c = flate2::Crc::new();
    c.update(bytes);
    format!("{:x}", c.sum())
}

pub fn nbt(tag: &CompoundTag) -> Vec<u8> {
    pc_nbt::write("", tag).unwrap()
}

/// A saved data that keeps the tag it was loaded with, standing in for `MapSavedData` (WP06).
pub struct RawSavedData {
    pub base: SavedDataBase,
    pub tag: CompoundTag,
}

impl RawSavedData {
    pub fn boxed(id: &str) -> Box<dyn SavedData> {
        Box::new(RawSavedData { base: SavedDataBase::new(id), tag: CompoundTag::new() })
    }
}

impl SavedData for RawSavedData {
    fn base(&self) -> &SavedDataBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut SavedDataBase {
        &mut self.base
    }

    fn load(&mut self, tag: &CompoundTag) {
        self.tag = tag.clone();
    }

    fn save(&self, tag: &mut CompoundTag) {
        *tag = self.tag.clone();
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// The region files in a folder, sorted by name.
pub fn region_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut files: Vec<PathBuf> =
        entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "mcr")).collect();
    files.sort();
    files
}

/// Every chunk in the region files of a folder, as `(file name, local x, local z, uncompressed NBT)`, in file name
/// order and then z, x order.
pub fn region_chunks(region_dir: &Path) -> Vec<(String, i32, i32, Vec<u8>)> {
    let mut out = Vec::new();
    for path in region_files(region_dir) {
        let name = path.file_name().unwrap().to_str().unwrap().to_owned();
        let mut region = RegionFile::open(&path).unwrap();
        for z in 0..32 {
            for x in 0..32 {
                if let Some(raw) = region.read_chunk(x, z).unwrap() {
                    let (bytes, stop) = raw.inflate();
                    assert!(stop.is_none(), "{name} {x},{z}: {stop:?}");
                    out.push((name.clone(), x, z, bytes));
                }
            }
        }
    }
    out
}

/// The chunk position of a region file's chunk.
pub fn chunk_pos(file_name: &str, x: i32, z: i32) -> (i32, i32) {
    let parts: Vec<&str> = file_name.split('.').collect();
    (parts[1].parse::<i32>().unwrap() * 32 + x, parts[2].parse::<i32>().unwrap() * 32 + z)
}

pub fn java_bool(b: bool) -> &'static str {
    if b { "true" } else { "false" }
}

fn player_line(name: &str, tag: &CompoundTag) -> String {
    let pos = tag.get_list("Pos");
    format!("player {name} {:?} {:?} {:?} {}", pos.get_double(0), pos.get_double(1), pos.get_double(2), crc(&nbt(tag)))
}

/// One chunk's lines of `StorageRef dump`.
pub fn dump_chunk(label: &str, level: &Level, chunk: &pc_world::chunk::LevelChunk, out: &mut Vec<String>) {
    let flat = chunk.to_flat();
    out.push(format!(
        "chunk {label} {} {} pop {} blocks {} data {} sky {} block {} height {} had {}",
        chunk.x,
        chunk.z,
        chunk.terrain_populated as i32,
        crc(&flat.blocks),
        crc(&flat.data),
        crc(&flat.sky_light),
        crc(&flat.block_light),
        crc(&chunk.heightmap),
        chunk.last_save_had_entities as i32
    ));
    for (i, ids) in chunk.entity_blocks.iter().enumerate() {
        for &id in ids {
            let e = level.entities.get(id).expect("listed entities are in the arena");
            let stored = e.downcast_ref::<pc_storage::entities::StoredEntity>().unwrap();
            let saved = save_entity(e).map_or("-".to_owned(), |t| crc(&nbt(&t)));
            let b = e.base();
            out.push(format!("  entity {i} {} {:?} {:?} {:?} {saved}", stored.save_id, b.x, b.y, b.z));
        }
    }
    for (_, entity) in chunk.block_entities.iter() {
        let mut tag = CompoundTag::new();
        entity.save(&mut tag);
        let b = entity.base();
        out.push(format!("  tile {} {} {} {} {}", tag.get_string("id"), b.x, b.y, b.z, crc(&nbt(&tag))));
    }
}

/// `StorageRef dump <world>`'s output, made through this crate: `level.dat` and the players by `LevelStorage` and
/// `PlayerIo`, the counters and the map by `SavedDataStorage`, the chunks by `McRegionChunkStorage::load`.
pub fn dump_world(base: &Path, id: &str) -> Vec<String> {
    let mut out = Vec::new();
    let source = McRegionLevelStorageSource::new(base);
    let mut storage = source.select(id, false, IoMode::Thread).unwrap();
    let d = storage.prepare_level().unwrap();
    out.push(format!(
        "level {} {} {} {} {} {} {} {} {} {} {} {} {}",
        d.get_seed(),
        d.get_x_spawn(),
        d.get_y_spawn(),
        d.get_z_spawn(),
        d.get_time(),
        d.get_size_on_disk(),
        d.get_dimension(),
        d.get_storage_version(),
        d.get_rain_time(),
        java_bool(d.is_raining()),
        d.get_thunder_time(),
        java_bool(d.is_thundering()),
        d.get_level_name()
    ));
    if let Some(tag) = d.get_loaded_player_tag() {
        out.push(player_line("level.dat", tag));
    }
    let players = storage.player_io().unwrap();
    let mut names: Vec<String> = std::fs::read_dir(base.join(id).join("players"))
        .map(|r| r.flatten().map(|e| e.file_name().to_str().unwrap().to_owned()).collect())
        .unwrap_or_default();
    names.sort();
    for name in names {
        let tag = players.load_player_tag(name.strip_suffix(".dat").unwrap()).unwrap();
        out.push(player_line(&name, &tag));
    }
    let mut saved = SavedDataStorage::for_storage(&storage);
    let mut counts = saved.id_counts().into_iter().map(|(k, v)| (k.to_owned(), v)).collect::<Vec<_>>();
    counts.sort();
    for (name, count) in counts {
        out.push(format!("idcount {name} {count}"));
    }
    if let Some(map) = saved.get("map_0", &RawSavedData::boxed) {
        let mut tag = CompoundTag::new();
        map.save(&mut tag);
        out.push(format!(
            "map map_0 {} {} {} {} {} {}",
            tag.get_int("xCenter"),
            tag.get_int("zCenter"),
            tag.get_byte("dimension"),
            tag.get_byte("scale"),
            crc(tag.get_byte_array("colors")),
            crc(&nbt(&tag))
        ));
    }
    for (label, kind, dir) in [
        ("overworld", DimensionKind::Normal, base.join(id)),
        ("nether", DimensionKind::Hell, base.join(id).join("DIM-1")),
    ] {
        let mut level = Level::new(LevelInfo::new(0, "ref"), kind.clone());
        let mut chunks = storage.create_chunk_storage(&kind).unwrap();
        for path in region_files(&dir.join("region")) {
            let name = path.file_name().unwrap().to_str().unwrap().to_owned();
            let region = RegionFile::open(&path).unwrap();
            let present: Vec<(i32, i32)> =
                (0..32).flat_map(|z| (0..32).map(move |x| (x, z))).filter(|&(x, z)| region.has_chunk(x, z)).collect();
            drop(region);
            for (x, z) in present {
                let (cx, cz) = chunk_pos(&name, x, z);
                match chunks.load(&mut level, cx, cz).unwrap() {
                    Some(chunk) => dump_chunk(label, &level, &chunk, &mut out),
                    None => out.push(format!("chunk {label} {cx} {cz} null")),
                }
            }
        }
    }
    out
}

/// What b1.7.3 keeps of a chunk's root when it loads and saves it again: unknown block ids become air, entity tags
/// `EntityIO` cannot make are dropped, and so are block entities it cannot make or place. `None` where Java skipped
/// or failed the chunk.
pub fn kept_by_java(root: &CompoundTag) -> Option<CompoundTag> {
    let mut root = root.clone();
    let level = root.get_compound_mut("Level")?;
    if !level.contains("Blocks") {
        return None;
    }
    let (x, z) = (level.get_int("xPos"), level.get_int("zPos"));
    let mut blocks_array = level.try_get_byte_array("Blocks").ok()?.to_vec();
    if blocks_array.len() != 32768 {
        return None;
    }
    block_fixer::fix(&mut blocks_array);
    let mut entities = Vec::new();
    for tag in level.get_list("Entities").try_compounds().ok()? {
        if check_entity_tag(tag).ok()? {
            entities.push(tag.clone());
        }
    }
    // The block entities b1.7.3 places, in its map's order: HashMap.put keeps a key's place and takes the new value.
    let registry = blocks();
    let mut tiles: TilePosMap<CompoundTag> = TilePosMap::new();
    for tag in level.get_list("TileEntities").try_compounds().ok()? {
        if !pc_world::block_entity::IDS.contains(&tag.get_string("id")) {
            continue;
        }
        let lx = tag.get_int("x").wrapping_sub(x.wrapping_mul(16));
        let (ly, lz) = (tag.get_int("y"), tag.get_int("z").wrapping_sub(z.wrapping_mul(16)));
        if !(0..16).contains(&lx) || !(0..128).contains(&ly) || !(0..16).contains(&lz) {
            continue;
        }
        let id = blocks_array[(lx << 11 | lz << 7 | ly) as usize];
        if id == 0 || !registry.is_entity_tile[id as usize] {
            continue;
        }
        tiles.insert(BlockPos::new(lx, ly, lz), tag.clone());
    }
    level.put_byte_array("Blocks", blocks_array);
    level.put_list("Entities", ListTag::Compound(entities));
    level.put_list("TileEntities", ListTag::Compound(tiles.iter().map(|(_, t)| t.clone()).collect()));
    Some(root)
}
