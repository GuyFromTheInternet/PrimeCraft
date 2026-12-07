//! The storage's behaviour where b1.7.3 decided it: `session.lock`, the `level.dat` juggling and its fallback, saved
//! data and `idcounts.dat`, player files, the size on disk, damaged chunks, the Alpha chunk storage, the world list.

mod common;

use common::*;
use pc_nbt::{CompoundTag, ListTag};
use pc_storage::chunk::{ChunkSnapshot, decode_chunk, finish_load, old_chunk_storage::old_chunk_file, save_in_level};
use pc_storage::{
    ChunkStorage, FileLevelStorage, FileLevelStorageSource, IoMode, LevelData, LevelStorage, LevelStorageSource,
    LevelSummary, McRegionLevelStorage, McRegionLevelStorageSource, MemoryLevelStorage, SavedDataStorage, StorageError,
};
use pc_world::dimension::DimensionKind;
use pc_world::level::{Level, LevelInfo};
use std::sync::OnceLock;

fn level(kind: DimensionKind) -> Level {
    Level::new(LevelInfo::new(42, "test"), kind)
}

/// The Java-made world's chunk at 0,0 (entities and block entities), loaded into `level`.
fn java_chunk(level: &mut Level) -> Box<pc_world::chunk::LevelChunk> {
    static NBT: OnceLock<Vec<u8>> = OnceLock::new();
    let bytes = NBT.get_or_init(|| {
        let base = world_copy("mcregion", "java-chunk");
        region_chunks(&base.join("mcregion/region"))
            .into_iter()
            .find(|(name, x, z, _)| name == "r.0.0.mcr" && (*x, *z) == (0, 0))
            .unwrap()
            .3
    });
    let (_, root) = pc_nbt::read(bytes).unwrap();
    finish_load(level, decode_chunk(&root, 0, 0).unwrap().unwrap())
}

#[test]
fn session_lock_holds_the_time_and_a_conflict_stops_saving() {
    for mode in [IoMode::Thread, IoMode::Inline] {
        let base = scratch(&format!("session-{mode:?}"));
        let mut storage = McRegionLevelStorage::with_mode(&base, "w", true, mode).unwrap();
        let lock = std::fs::read(base.join("w/session.lock")).unwrap();
        assert_eq!(lock, storage.session_id().to_be_bytes());
        assert!(base.join("w/data").is_dir() && base.join("w/players").is_dir());
        storage.check_session().unwrap();

        let mut level = level(DimensionKind::Normal);
        let mut chunk = java_chunk(&mut level);
        let mut chunks = storage.create_chunk_storage(&DimensionKind::Normal).unwrap();
        chunks.save(&level, &mut chunk).unwrap();
        chunks.flush();
        assert!(base.join("w/region/r.0.0.mcr").exists());

        // Another game opens the world.
        let other = McRegionLevelStorage::with_mode(&base, "w", true, IoMode::Inline).unwrap();
        let err = storage.check_session().unwrap_err();
        assert!(matches!(err, StorageError::LevelConflict(m) if m == pc_storage::error::CONFLICT_MESSAGE));
        let size = std::fs::metadata(base.join("w/region/r.0.0.mcr")).unwrap().len();
        chunk.x = 1;
        // The IO thread finds the conflict before writing; the save after that fails on the tick thread.
        let _ = chunks.save(&level, &mut chunk);
        chunks.flush();
        assert!(chunks.save(&level, &mut chunk).unwrap_err().is_level_conflict());
        assert_eq!(std::fs::metadata(base.join("w/region/r.0.0.mcr")).unwrap().len(), size);
        let mut data = LevelData::new(1, "w");
        storage.save_level_data(&mut data);
        storage.flush();
        assert!(!base.join("w/level.dat").exists(), "no level.dat after a conflict");
        other.check_session().unwrap();
        drop(other);

        let fresh = FileLevelStorage::with_mode(&base, "v", false, mode).unwrap();
        std::fs::write(base.join("v/session.lock"), [1, 2, 3]).unwrap();
        let err = fresh.check_session().unwrap_err();
        assert!(matches!(err, StorageError::LevelConflict(m) if m == pc_storage::error::SESSION_LOCK_MESSAGE));
    }
}

#[test]
fn level_dat_is_written_through_new_and_old() {
    let base = scratch("level-dat");
    let mut storage = McRegionLevelStorage::new(&base, "w", false).unwrap();
    assert!(storage.prepare_level().is_none());
    let mut data = LevelData::new(-7, "first");
    storage.save_level_data(&mut data);
    storage.flush();
    assert!(base.join("w/level.dat").exists());
    assert!(!base.join("w/level.dat_old").exists());
    assert_eq!(storage.prepare_level().unwrap().get_level_name(), "first");
    // Only the form with players marks the data as McRegion's.
    assert_eq!(storage.prepare_level().unwrap().get_storage_version(), 0);

    data.set_level_name("second");
    let mut player = CompoundTag::new();
    player.put_int("Dimension", -1);
    storage.save_level_data_with_players(&mut data, Some(player));
    storage.flush();
    assert!(!base.join("w/level.dat_new").exists());
    let now = storage.prepare_level().unwrap();
    assert_eq!((now.get_level_name(), now.get_storage_version(), now.get_dimension()), ("second", 19132, -1));
    assert_eq!(
        LevelData::read_level_dat(&std::fs::read(base.join("w/level.dat_old")).unwrap()).unwrap().get_level_name(),
        "first"
    );

    // A damaged level.dat falls back to level.dat_old, as prepareLevel and getDataTagFor did.
    std::fs::write(base.join("w/level.dat"), b"not gzip").unwrap();
    assert_eq!(storage.prepare_level().unwrap().get_level_name(), "first");
    let source = McRegionLevelStorageSource::new(&base);
    assert_eq!(source.get_data_tag_for("w").unwrap().get_level_name(), "first");
}

#[test]
fn size_on_disk_counts_what_the_region_files_grew_by() {
    let base = scratch("size-on-disk");
    let mut storage = McRegionLevelStorage::new(&base, "w", false).unwrap();
    let mut level = level(DimensionKind::Normal);
    let mut chunk = java_chunk(&mut level);
    let mut chunks = storage.create_chunk_storage(&DimensionKind::Normal).unwrap();
    let mut data = LevelData::new(1, "w");
    storage.save_level_data(&mut data);
    for x in 0..3 {
        chunk.x = x;
        chunks.save(&level, &mut chunk).unwrap();
    }
    storage.save_level_data(&mut data);
    storage.flush();
    let file = std::fs::metadata(base.join("w/region/r.0.0.mcr")).unwrap().len() as i64;
    // The first chunk added the header's two sectors too. The level.dat written counts every chunk queued before it;
    // the caller's data, what the IO thread had written when it was saved, and the rest at the next save.
    assert_eq!(storage.prepare_level().unwrap().get_size_on_disk(), file);
    assert!(data.get_size_on_disk() <= file);
    storage.save_level_data(&mut data);
    assert_eq!(data.get_size_on_disk(), file);
}

#[test]
fn saved_data_and_id_counts() {
    let base = scratch("saved-data");
    let storage = McRegionLevelStorage::new(&base, "w", false).unwrap();
    let mut saved = SavedDataStorage::for_storage(&storage);
    assert!(saved.get("map_0", &MapSavedData::boxed).is_none());
    assert_eq!(saved.get_next_id("map"), 0);
    assert_eq!(saved.get_next_id("map"), 1);
    assert_eq!(saved.get_next_id("other"), 0);
    let mut map = MapSavedData::boxed("map_1");
    let mut tag = CompoundTag::new();
    tag.put_int("xCenter", 5);
    map.load(&tag);
    saved.set("map_1", map);
    saved.save();
    saved.flush();
    assert!(!base.join("w/data/map_1.dat").exists(), "clean data is not written");
    saved.get("map_1", &MapSavedData::boxed).unwrap().set_dirty();
    saved.save();
    saved.flush();
    assert!(!saved.get("map_1", &MapSavedData::boxed).unwrap().is_dirty());

    // idcounts.dat is plain NBT; data files are gzipped, their root holding "data".
    let (_, counts) = pc_nbt::read(&std::fs::read(base.join("w/data/idcounts.dat")).unwrap()).unwrap();
    assert_eq!((counts.get_short("map"), counts.get_short("other")), (1, 0));
    let (_, root) = pc_nbt::read_compressed(&std::fs::read(base.join("w/data/map_1.dat")).unwrap()).unwrap();
    assert_eq!(root.get_compound("data").get_int("xCenter"), 5);

    // A new storage reads both back; counters wrap as shorts; other tags in idcounts are ignored.
    let mut counts = counts.clone();
    counts.put_short("wrap", i16::MAX);
    counts.put_int("not a short", 3);
    std::fs::write(base.join("w/data/idcounts.dat"), pc_nbt::write("", &counts).unwrap()).unwrap();
    let mut again = SavedDataStorage::for_storage(&storage);
    assert_eq!(again.get("map_1", &MapSavedData::boxed).unwrap().id(), "map_1");
    assert_eq!(again.get_next_id("map"), 2);
    assert_eq!(again.get_next_id("wrap"), i16::MIN as i32);
    assert_eq!(again.id_count("not a short"), None);

    // A data file that fails to read leaves the new, empty data, as Java did.
    std::fs::write(base.join("w/data/map_9.dat"), b"broken").unwrap();
    let data = again.get("map_9", &MapSavedData::boxed).unwrap();
    let blank = data.downcast_ref::<MapSavedData>().unwrap();
    assert_eq!((blank.x_center, blank.scale), (0, 0));
    assert!(blank.colors.iter().all(|&c| c == 0));

    let mut memory = SavedDataStorage::for_storage(&MemoryLevelStorage);
    assert_eq!(memory.get_next_id("map"), 0);
    assert_eq!(memory.get_next_id("map"), 1);
}

#[test]
fn player_files() {
    let base = scratch("players");
    let storage = McRegionLevelStorage::new(&base, "w", true).unwrap();
    let players = storage.player_io().unwrap();
    assert!(players.load_player_tag("Nobody").is_none());
    let mut tag = CompoundTag::new();
    tag.put_list("Pos", ListTag::Double(vec![1.0, 2.0, 3.0]));
    players.save("Steve", tag.clone());
    // The load waits for the save queued before it.
    assert_eq!(nbt(&players.load_player_tag("Steve").unwrap()), nbt(&tag));
    tag.put_int("Score", 9);
    players.save("Steve", tag.clone());
    players.flush();
    assert!(!base.join("w/players/_tmp_.dat").exists());
    let (_, read) = pc_nbt::read_compressed(&std::fs::read(base.join("w/players/Steve.dat")).unwrap()).unwrap();
    assert_eq!(read.get_int("Score"), 9);
    std::fs::write(base.join("w/players/Bad.dat"), b"x").unwrap();
    assert!(players.load_player_tag("Bad").is_none());

    // Without a players folder the save fails and is logged; nothing stops.
    let no_dir = McRegionLevelStorage::new(&base, "u", false).unwrap();
    no_dir.player_io().unwrap().save("Steve", tag);
    no_dir.player_io().unwrap().flush();
    assert!(!base.join("u/players").exists());
}

#[test]
fn chunks_load_in_the_background_and_in_order() {
    let base = world_copy("mcregion", "background");
    let source = McRegionLevelStorageSource::new(&base);
    let storage = source.select("mcregion", false, IoMode::Thread).unwrap();
    let mut chunks = storage.chunk_storage(&DimensionKind::Normal);
    let wanted = [(0, 0), (-1, -1), (5, 5), (1, 1)];
    for (x, z) in wanted {
        chunks.request_load(x, z);
    }
    chunks.flush();
    let loaded = chunks.take_loaded();
    assert_eq!(loaded.iter().map(|l| (l.x, l.z)).collect::<Vec<_>>(), wanted);
    let mut level = level(DimensionKind::Normal);
    for l in loaded {
        match l.result.unwrap() {
            Some(data) => {
                let chunk = finish_load(&mut level, data);
                assert_eq!((chunk.x, chunk.z), (l.x, l.z));
                level.insert_chunk(chunk);
                level.load_chunk(l.x, l.z);
            }
            None => assert_eq!((l.x, l.z), (5, 5)),
        }
    }
    // Chunk 0,0's four entities and chunk -1,-1's two are in the level.
    assert_eq!(level.entities.order.len(), 6);
    assert_eq!(level.tile_entity_list.len(), 7);

    // A save queued before a load of the same chunk is what the load reads.
    let mut chunk = level.remove_chunk(0, 0).unwrap();
    chunk.terrain_populated = false;
    level.set_time(999);
    chunks.save(&level, &mut chunk).unwrap();
    let mut other = pc_world::level::Level::new(LevelInfo::new(42, "other"), DimensionKind::Normal);
    let again = chunks.load(&mut other, 0, 0).unwrap().unwrap();
    assert!(!again.terrain_populated);
    level.insert_chunk(chunk);
    assert!(save_in_level(&mut chunks, &mut level, 0, 0).unwrap());
    assert!(!save_in_level(&mut chunks, &mut level, 9, 9).unwrap());
}

fn chunk_root(edit: impl FnOnce(&mut CompoundTag)) -> CompoundTag {
    let mut level = level(DimensionKind::Normal);
    let chunk = java_chunk(&mut level);
    let mut root = ChunkSnapshot::capture(&level, &chunk).to_tag();
    edit(root.get_compound_mut("Level").unwrap());
    root
}

#[test]
fn damaged_chunks_load_as_java_or_fail_cleanly() {
    let decode = |root: &CompoundTag| decode_chunk(root, 0, 0);
    // No Level, or no Blocks: skipped.
    assert!(decode(&CompoundTag::new()).unwrap().is_none());
    assert!(decode(&chunk_root(|l| drop(l.remove("Blocks")))).unwrap().is_none());
    // Blocks of the wrong length, or a field of the wrong type: the load fails.
    assert!(decode(&chunk_root(|l| l.put_byte_array("Blocks", vec![1; 100]))).is_err());
    assert!(decode(&chunk_root(|l| l.put_int("TerrainPopulated", 1))).is_err());
    assert!(decode(&chunk_root(|l| l.put_list("Entities", ListTag::Int(vec![1])))).is_err());
    // An entity that Entity.load throws on fails the chunk; one EntityIO cannot make is skipped, but counts.
    let bad_entity = chunk_root(|l| {
        let mut e = CompoundTag::new();
        e.put_string("id", "Pig");
        l.get_list_mut("Entities").unwrap().compounds_mut().unwrap().push(e);
    });
    assert!(decode(&bad_entity).is_err());
    let unknown_entity = chunk_root(|l| {
        let mut e = CompoundTag::new();
        e.put_string("id", "Mob");
        *l.get_list_mut("Entities").unwrap() = ListTag::Compound(vec![e]);
    });
    let data = decode(&unknown_entity).unwrap().unwrap();
    assert!(data.entities.is_empty() && data.chunk.last_save_had_entities);
    // Missing light or heightmap: zeros, and the heightmap is worked out on the tick thread.
    let data = decode(&chunk_root(|l| drop(l.remove("SkyLight")))).unwrap().unwrap();
    assert!(data.recalc_heightmap);
    let mut level = level(DimensionKind::Normal);
    let chunk = finish_load(&mut level, data);
    assert!(chunk.unsaved && chunk.heightmap.iter().any(|&h| h > 60));
    let data = decode(&chunk_root(|l| drop(l.remove("Data")))).unwrap().unwrap();
    assert!(!data.recalc_heightmap && data.chunk.to_flat().data.iter().all(|&b| b == 0));
    // A chunk stored elsewhere is moved to where it was asked for; its block entities, now outside it, are dropped.
    let data = decode_chunk(&chunk_root(|_| {}), 3, 4).unwrap().unwrap();
    assert_eq!((data.chunk.x, data.chunk.z, data.chunk.block_entities.len()), (3, 4, 0));
    // Block entities with no entity block under them, or of an unknown id, are dropped.
    let data = decode(&chunk_root(|l| {
        let tiles = l.get_list_mut("TileEntities").unwrap().compounds_mut().unwrap();
        tiles[0].put_int("y", 120);
        tiles[1].put_string("id", "Hopper");
    }))
    .unwrap()
    .unwrap();
    assert_eq!(data.chunk.block_entities.len(), 5);
    // Unknown block ids become air.
    let data = decode(&chunk_root(|l| {
        let mut blocks = l.get_byte_array("Blocks").to_vec();
        blocks[5] = 255;
        l.put_byte_array("Blocks", blocks);
    }))
    .unwrap()
    .unwrap();
    assert_eq!(data.chunk.get_tile(0, 5, 0), 0);
}

#[test]
fn a_damaged_region_does_not_stop_the_storage() {
    let base = world_copy("mcregion", "damaged-region");
    let region = base.join("mcregion/region/r.0.0.mcr");
    let mut bytes = std::fs::read(&region).unwrap();
    // Chunk 0,0's data: its sector, then garbage where the zlib stream was.
    let sector = u32::from_be_bytes([0, bytes[0], bytes[1], bytes[2]]) as usize;
    for b in &mut bytes[sector * 4096 + 5..sector * 4096 + 64] {
        *b = 0x55;
    }
    std::fs::write(&region, bytes).unwrap();
    let source = McRegionLevelStorageSource::new(&base);
    let storage = source.select("mcregion", false, IoMode::Thread).unwrap();
    let mut chunks = storage.chunk_storage(&DimensionKind::Normal);
    let mut level = level(DimensionKind::Normal);
    assert!(chunks.load(&mut level, 0, 0).is_err());
    assert!(chunks.load(&mut level, 1, 0).unwrap().is_some());
}

#[test]
fn alpha_chunks_load_and_save_as_files() {
    let base = world_copy("alpha", "alpha-storage");
    let source = FileLevelStorageSource::new(&base);
    assert_eq!(source.get_name(), "Old Format");
    let mut storage = source.select_level("alpha", false).unwrap();
    assert_eq!(storage.prepare_level().unwrap().get_level_name(), "WP10 Alpha");
    let mut chunks = storage.create_chunk_storage(&DimensionKind::Normal).unwrap();
    let mut level = level(DimensionKind::Normal);
    let path = old_chunk_file(&base.join("alpha"), -1, -1, false).unwrap();
    assert!(path.ends_with("1r/1r/c.-1.-1.dat"));
    let (_, original) = pc_nbt::read_compressed(&std::fs::read(&path).unwrap()).unwrap();
    level.set_time(original.get_compound("Level").get_long("LastUpdate"));
    let mut chunk = chunks.load(&mut level, -1, -1).unwrap().unwrap();
    assert!(chunks.load(&mut level, 7, 7).unwrap().is_none());
    // Reading made the folders of the missing chunk, as getFile did with create set.
    assert!(base.join("alpha/7/7").is_dir());
    let mut data = storage.prepare_level().unwrap();
    // With the file gone, the save only adds its new length.
    let size_before = data.get_size_on_disk();
    std::fs::remove_file(&path).unwrap();
    chunks.save(&level, &mut chunk).unwrap();
    chunks.flush();
    let (_, written) = pc_nbt::read_compressed(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(nbt(&written), nbt(&original));
    assert!(!base.join("alpha/tmp_chunk.dat").exists());
    storage.save_level_data(&mut data);
    storage.flush();
    assert_eq!(data.get_size_on_disk(), size_before + std::fs::metadata(&path).unwrap().len() as i64);
    // Saving over the file takes its old length off first.
    chunks.save(&level, &mut chunk).unwrap();
    chunks.flush();
    storage.save_level_data(&mut data);
    assert_eq!(data.get_size_on_disk(), size_before + std::fs::metadata(&path).unwrap().len() as i64);
    // A damaged file reads as no chunk, as Java caught everything there.
    std::fs::write(&path, b"broken").unwrap();
    assert!(chunks.load(&mut level, -1, -1).unwrap().is_none());
    // The Nether's are in DIM-1.
    let mut nether = storage.create_chunk_storage(&DimensionKind::Hell).unwrap();
    let mut hell = Level::new(LevelInfo::new(42, "test"), DimensionKind::Hell);
    assert!(nether.load(&mut hell, 0, 0).unwrap().is_some());
    assert_eq!(source.get_level_list(), Vec::<LevelSummary>::new());
}

#[test]
fn world_list_rename_and_delete() {
    let base = scratch("world-list");
    for (id, name, played) in [("b", "Bee", 5), ("a", "", 5), ("c", "Sea", 9)] {
        let mut tag = LevelData::new(1, name).create_tag_at(played);
        tag.put_int("version", 19132);
        std::fs::create_dir_all(base.join(id)).unwrap();
        std::fs::write(base.join(id).join("level.dat"), LevelData::level_dat_bytes(tag).unwrap()).unwrap();
    }
    std::fs::create_dir_all(base.join("not a world")).unwrap();
    std::fs::write(base.join("stray.txt"), b"").unwrap();
    let source = McRegionLevelStorageSource::new(&base);
    let mut list = source.get_level_list();
    LevelSummary::sort(&mut list);
    let names: Vec<(&str, &str)> = list.iter().map(|s| (s.id.as_str(), s.name.as_str())).collect();
    assert_eq!(names, [("c", "Sea"), ("a", "a"), ("b", "Bee")]);

    source.rename_level("a", "Renamed");
    assert_eq!(source.get_data_tag_for("a").unwrap().get_level_name(), "Renamed");
    source.delete_level("b");
    assert!(!base.join("b").exists());
    assert_eq!(source.get_level_list().len(), 2);
}
