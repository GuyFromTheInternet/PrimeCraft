//! WP10 against a world the Java game made (`tests/data/worlds/mcregion`, written by `tools/java-ref/StorageRef.java
//! gen`): every chunk through `LevelChunk` and back to the same uncompressed NBT; the world read through the storage
//! as `StorageRef dump` reads it (`tests/data/java_dump_ref.txt`); and the world saved again through the storage,
//! which must read back the same. That last world stays in the test target's scratch folder, for the Java loader:
//!
//! ```sh
//! java -cp "target/java-ref;D:/Downoloads/MinecraftMod/minecraft/bin;<libs>" StorageRef dump \
//!     <CARGO_TARGET_TMPDIR>/wp10/rust-world/mcregion <scratch>
//! ```
//!
//! whose output is checked in as `tests/data/rust_world_java_dump.txt`.

mod common;

use common::*;
use pc_nbt::CompoundTag;
use pc_storage::chunk::{ChunkSnapshot, decode_chunk, finish_load};
use pc_storage::{IoMode, LevelStorage, McRegionLevelStorageSource, SavedDataStorage};
use pc_world::dimension::DimensionKind;
use pc_world::level::{Level, LevelInfo};
use std::path::Path;

/// Reads a chunk's NBT as the storage does, finishes it in a level whose clock is at the chunk's `LastUpdate`, and
/// writes it again.
fn round_trip(original: &[u8], x: i32, z: i32, kind: &DimensionKind) -> Vec<u8> {
    let (_, root) = pc_nbt::read(original).unwrap();
    let mut level = Level::new(LevelInfo::new(42, "round trip"), kind.clone());
    level.set_time(root.get_compound("Level").get_long("LastUpdate"));
    let data = decode_chunk(&root, x, z).unwrap().expect("a chunk");
    let chunk = finish_load(&mut level, data);
    ChunkSnapshot::capture(&level, &chunk).to_nbt()
}

#[test]
fn java_chunks_round_trip_byte_identical() {
    let base = world_copy("mcregion", "round-trip");
    let mut count = 0;
    for (dir, kind) in [("region", DimensionKind::Normal), ("DIM-1/region", DimensionKind::Hell)] {
        for (name, x, z, original) in region_chunks(&base.join("mcregion").join(dir)) {
            let (cx, cz) = chunk_pos(&name, x, z);
            assert!(round_trip(&original, cx, cz, &kind) == original, "{dir}/{name} chunk {cx},{cz} differs");
            count += 1;
        }
    }
    assert_eq!(count, 13);
}

/// A chunk read with its light comes in joined, so the light engine keeps its saved light instead of lighting the
/// chunk again. Where b1.7.3 saved stale light by a border (its generated lava, for one), the engine settles it there,
/// as ARCHITECTURE.md says; everywhere else the saved light stays.
#[test]
fn the_light_engine_does_not_relight_saved_chunks() {
    let base = world_copy("mcregion", "saved-light");
    for (dir, kind) in [("region", DimensionKind::Normal), ("DIM-1/region", DimensionKind::Hell)] {
        let mut level = Level::new(LevelInfo::new(42, "saved light"), kind.clone());
        for (name, x, z, original) in region_chunks(&base.join("mcregion").join(dir)) {
            let (cx, cz) = chunk_pos(&name, x, z);
            let (_, root) = pc_nbt::read(&original).unwrap();
            let chunk = finish_load(&mut level, decode_chunk(&root, cx, cz).unwrap().expect("a chunk"));
            assert_eq!(chunk.light_state, pc_world::light::LightState::Joined, "{dir}: chunk {cx},{cz}");
            level.insert_chunk(chunk);
        }
        level.update_lights();
        assert_eq!(level.light_engine().stats.chunks_lit, 0, "{dir}: a saved chunk was lit again");
    }
}

#[test]
fn harness_chunks_round_trip_as_java_keeps_them() {
    // WP01's single chunks from the harness saves, with entities and many block entities.
    let dir = Path::new(DATA).join("chunks");
    let mut names: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).collect();
    names.sort();
    assert!(!names.is_empty());
    for path in names {
        let (original, stop) = pc_nbt::io::inflate_zlib(&std::fs::read(&path).unwrap());
        assert!(stop.is_none());
        let (_, root) = pc_nbt::read(&original).unwrap();
        let level = root.get_compound("Level");
        let (x, z) = (level.get_int("xPos"), level.get_int("zPos"));
        let kind = if path.to_str().unwrap().contains("nether") { DimensionKind::Hell } else { DimensionKind::Normal };
        let expected = nbt(&kept_by_java(&root).unwrap());
        let written = round_trip(&original, x, z, &kind);
        assert!(written == expected, "{} differs from what b1.7.3 keeps", path.display());
        if expected != original {
            eprintln!("{}: b1.7.3 drops part of it on load", path.display());
        }
    }
}

#[test]
fn reads_the_java_world_as_java_does() {
    let base = world_copy("mcregion", "dump");
    let ours = dump_world(&base, "mcregion");
    let java: Vec<&str> = include_str!("data/java_dump_ref.txt").lines().collect();
    assert_eq!(ours, java);
}

/// Saves the checked-in world again through the storage, into `<out>/mcregion`, as the game would: `level.dat`
/// first (Java's `Level.save` wrote it before the chunks), then the player, the map and its counter, then every chunk.
fn save_again(from: &Path, out: &Path) {
    let source = McRegionLevelStorageSource::new(from);
    let mut old = source.select("mcregion", false, IoMode::Thread).unwrap();
    let mut data = old.prepare_level().unwrap();
    let player = old.player_io().unwrap().load_player_tag("Tester").unwrap();
    let mut old_saved = SavedDataStorage::for_storage(&old);
    let map = old_saved.get("map_0", &MapSavedData::boxed).unwrap();
    let mut map_tag = CompoundTag::new();
    map.save(&mut map_tag);

    let target = McRegionLevelStorageSource::new(out);
    let mut new = target.select("mcregion", true, IoMode::Thread).unwrap();
    let first_player = data.get_loaded_player_tag().cloned();
    new.save_level_data_with_players(&mut data, first_player);
    new.player_io().unwrap().save("Tester", player);
    let mut saved = SavedDataStorage::for_storage(&new);
    assert_eq!(saved.get_next_id("map"), 0);
    let mut map = MapSavedData::boxed("map_0");
    map.load(&map_tag);
    map.set_dirty();
    saved.set("map_0", map);
    saved.save();

    for (dir, kind) in [("region", DimensionKind::Normal), ("DIM-1/region", DimensionKind::Hell)] {
        let mut level = Level::new(LevelInfo::new(data.get_seed(), "copy"), kind.clone());
        let mut from_chunks = old.create_chunk_storage(&kind).unwrap();
        let mut to_chunks = new.create_chunk_storage(&kind).unwrap();
        for (name, x, z, original) in region_chunks(&from.join("mcregion").join(dir)) {
            let (cx, cz) = chunk_pos(&name, x, z);
            let mut chunk = from_chunks.load(&mut level, cx, cz).unwrap().unwrap();
            let (_, root) = pc_nbt::read(&original).unwrap();
            level.set_time(root.get_compound("Level").get_long("LastUpdate"));
            to_chunks.save(&level, &mut chunk).unwrap();
        }
        to_chunks.flush();
    }
    new.flush();
}

#[test]
fn a_world_saved_here_reads_back_the_same() {
    let from = world_copy("mcregion", "save-again-from");
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wp10").join("rust-world");
    let _ = std::fs::remove_dir_all(&out);
    save_again(&from, &out);

    // The same chunks, byte for byte once inflated.
    for dir in ["region", "DIM-1/region"] {
        let ours = region_chunks(&out.join("mcregion").join(dir));
        let java = region_chunks(&from.join("mcregion").join(dir));
        assert_eq!(ours.len(), java.len());
        for (a, b) in ours.iter().zip(&java) {
            assert!(a == b, "{dir}/{} chunk {},{} differs", a.0, a.1, a.2);
        }
    }
    // The other files: the same NBT (gzip headers aside), and level.dat but for when it was last played.
    let read_gz = |p: &Path| pc_nbt::read_compressed(&std::fs::read(p).unwrap()).unwrap().1;
    for file in ["players/Tester.dat", "data/map_0.dat"] {
        let (a, b) = (read_gz(&out.join("mcregion").join(file)), read_gz(&from.join("mcregion").join(file)));
        assert_eq!(nbt(&a), nbt(&b), "{file}");
    }
    let idcounts = |p: &Path| std::fs::read(p.join("mcregion/data/idcounts.dat")).unwrap();
    assert_eq!(idcounts(&out), idcounts(&from));
    let level_dat = |p: &Path| {
        let mut root = read_gz(&p.join("mcregion/level.dat"));
        root.get_compound_mut("Data").unwrap().remove("LastPlayed");
        nbt(&root)
    };
    assert_eq!(level_dat(&out), level_dat(&from));
    assert!(out.join("mcregion/session.lock").exists());
    assert!(!out.join("mcregion/level.dat_new").exists());

    // And read through the storage, the same as Java read the original.
    let java: Vec<&str> = include_str!("data/java_dump_ref.txt").lines().collect();
    let copy = scratch("rust-world-dump");
    copy_tree(&out.join("mcregion"), &copy.join("mcregion"));
    assert_eq!(dump_world(&copy, "mcregion"), java);
    eprintln!("world saved here: {}", out.join("mcregion").display());
}

#[test]
fn the_java_loader_read_the_world_saved_here_as_the_original() {
    // tools/java-ref/StorageRef.java dump, run on the world a_world_saved_here_reads_back_the_same writes, gave this.
    let java_on_ours: Vec<&str> = include_str!("data/rust_world_java_dump.txt").lines().collect();
    let java_on_java: Vec<&str> = include_str!("data/java_dump_ref.txt").lines().collect();
    assert_eq!(java_on_ours, java_on_java);
}
