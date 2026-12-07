//! Save files from the Java game (tests/data/README.md): `level.dat` through `LevelData`, a player file, and chunks
//! through region files, each read and written back to the bytes Java wrote. `LevelData` is checked against
//! tools/java-ref/LevelDataRef.java's output.

use pc_nbt::CompoundTag;
use pc_storage::region::region_files::MAX_OPEN;
use pc_storage::{LevelData, RawChunk, RegionFile, RegionFiles};
use std::path::{Path, PathBuf};

const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data");

fn reference(key: &str) -> Vec<&'static str> {
    include_str!("data/level_data_ref.txt")
        .lines()
        .map(|l| l.split(' ').collect::<Vec<_>>())
        .find(|f| f[0] == key)
        .unwrap_or_else(|| panic!("no {key} line"))[1..]
        .to_vec()
}

fn hex(tag: &CompoundTag) -> String {
    pc_nbt::write("", tag).unwrap().iter().map(|b| format!("{b:02x}")).collect()
}

fn getters(d: &LevelData) -> Vec<String> {
    [
        d.get_seed().to_string(),
        d.get_x_spawn().to_string(),
        d.get_y_spawn().to_string(),
        d.get_z_spawn().to_string(),
        d.get_time().to_string(),
        d.get_last_played().to_string(),
        d.get_size_on_disk().to_string(),
        d.get_dimension().to_string(),
        d.get_storage_version().to_string(),
        d.get_rain_time().to_string(),
        d.is_raining().to_string(),
        d.get_thunder_time().to_string(),
        d.is_thundering().to_string(),
        d.get_loaded_player_tag().is_some().to_string(),
    ]
    .to_vec()
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("saves").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn level_dat_reads_and_writes_back_as_java_wrote_it() {
    let file = std::fs::read(format!("{DATA}/level.dat")).unwrap();
    let d = LevelData::read_level_dat(&file).unwrap();
    assert_eq!(getters(&d), reference("file-get"));

    // createTag, with the LastPlayed it was read with, is the Data compound as the file holds it.
    let again = d.create_tag_at(d.get_last_played());
    assert_eq!(hex(&again), reference("file-again")[0]);
    let bytes = LevelData::level_dat_bytes(again).unwrap();
    assert_eq!(pc_nbt::io::inflate_gzip(&bytes).0, pc_nbt::io::inflate_gzip(&file).0, "the whole file, uncompressed");

    // `new LevelData(rhs)` is a clone.
    assert_eq!(hex(&d.clone().create_tag_at(5)), reference("file-copy")[0]);
}

#[test]
fn level_data_builds_tags_as_java_does() {
    let fresh = LevelData::new(-4_977_390_124_364_893_117, "New World").create_tag_at(1_234_567_890_123);
    assert_eq!(hex(&fresh), reference("new")[0]);

    let mut d = LevelData::new(42, "Mundo \u{f1}");
    d.set_spawn(1, 64, -3);
    d.set_x_spawn(7);
    d.set_time(24000);
    d.set_size_on_disk(123_456);
    d.set_raining(true);
    d.set_rain_time(500);
    d.set_thundering(true);
    d.set_thunder_time(-1);
    d.set_storage_version(19132);
    d.set_level_name("Renamed \u{44f}");
    assert_eq!(getters(&d), reference("setters-get"));
    assert_eq!(hex(&d.create_tag_at(1)), reference("setters")[0]);

    let empty = LevelData::from_tag(&CompoundTag::new()).create_tag_at(0);
    assert_eq!(hex(&empty), reference("empty")[0]);

    // A field of the wrong type: Java's getter throws ClassCastException, which prepareLevel catches.
    let mut bad = CompoundTag::new();
    bad.put_string("RandomSeed", "7");
    assert!(LevelData::try_from_tag(&bad).is_err());
    assert_eq!(LevelData::from_tag(&bad).get_seed(), 0);
}

#[test]
fn player_file_reads_and_writes_back() {
    let file = std::fs::read(format!("{DATA}/player.dat")).unwrap();
    let (name, player) = pc_nbt::read_compressed(&file).unwrap();
    assert_eq!(name, "");
    assert_eq!(hex(&player), reference("player")[0]);
    let written = pc_nbt::write_compressed("", &player).unwrap();
    assert_eq!(pc_nbt::io::inflate_gzip(&written).0, pc_nbt::io::inflate_gzip(&file).0);

    // The same compound as level.dat's Player.
    let level = LevelData::read_level_dat(&std::fs::read(format!("{DATA}/level.dat")).unwrap()).unwrap();
    assert_eq!(level.get_loaded_player_tag(), Some(&player));
    assert_eq!(player.get_list("Inventory").len(), player.get_list("Inventory").compounds().len());
    assert!(!player.get_list("Inventory").is_empty());
}

/// The test chunks: file name, chunk x and z, and how many entities and tile entities each has.
const CHUNKS: [(&str, i32, i32, usize, usize); 5] = [
    ("af2_-10_-4", -10, -4, 5, 0),
    ("af2_2_-8", 2, -8, 0, 3),
    ("fcworld_0_1", 0, 1, 0, 80),
    ("harness-nether_-8_-8", -8, -8, 0, 0),
    ("harness_0_0", 0, 0, 21, 0),
];

#[test]
fn chunks_read_and_write_back_as_java_wrote_them() {
    let dir = scratch("chunks");
    let mut region = RegionFile::open(dir.join("r.0.0.mcr")).unwrap();
    for (i, (file, x, z, entities, tile_entities)) in CHUNKS.into_iter().enumerate() {
        let raw = RawChunk { version: 2, data: std::fs::read(format!("{DATA}/chunks/{file}.zlib")).unwrap() };
        let (nbt, err) = raw.inflate();
        assert!(err.is_none(), "{file}");
        let (name, root) = raw.read_nbt().unwrap();
        assert_eq!(pc_nbt::write(&name, &root).unwrap(), nbt, "{file}: written back");

        let level = root.get_compound("Level");
        assert_eq!((level.get_int("xPos"), level.get_int("zPos")), (x, z), "{file}");
        assert_eq!(level.get_byte_array("Blocks").len(), 32768, "{file}");
        assert_eq!(level.get_list("Entities").len(), entities, "{file}");
        assert_eq!(level.get_list("TileEntities").len(), tile_entities, "{file}");

        // Through a region file and back.
        let (rx, rz) = (i as i32, 31 - i as i32);
        region.write_chunk_nbt(rx, rz, &name, &root).unwrap();
        let stored = region.read_chunk(rx, rz).unwrap().expect("written");
        assert_eq!(stored.inflate().0, nbt, "{file}: through a region file");
    }
}

#[test]
fn region_cache_closes_everything_at_256() {
    let dir = scratch("cache");
    let mut files = RegionFiles::new();
    assert_eq!(RegionFiles::region_path(&dir, -1, -33), dir.join("region").join("r.-1.-2.mcr"));
    assert_eq!(RegionFiles::region_path(&dir, 31, 32), dir.join("region").join("r.0.1.mcr"));

    // Chunk (-1, -33) is chunk (31, 31) of r.-1.-2.
    let mut tag = CompoundTag::new();
    tag.put_int("x", 1);
    files.write_chunk_nbt(&dir, -1, -33, &tag).unwrap();
    assert!(files.get(&dir, -1, -33).unwrap().has_chunk(31, 31));
    let raw = files.get_chunk_input(&dir, -1, -33).unwrap().unwrap();
    assert_eq!(raw.read_nbt().unwrap().1, tag);
    assert_eq!(files.take_added_bytes(&dir, -1, -33).unwrap(), 8192 + 4096);
    assert_eq!(files.take_added_bytes(&dir, -1, -33).unwrap(), 0);

    // The same file for every chunk of a region.
    files.get(&dir, 0, 0).unwrap();
    files.get(&dir, 31, 31).unwrap();
    assert_eq!(files.open_count(), 2);

    for i in 2..MAX_OPEN as i32 {
        files.get(&dir, i * 32, 0).unwrap();
    }
    assert_eq!(files.open_count(), MAX_OPEN);
    // One more: all 256 close first, and the new one is the only one open.
    files.get(&dir, 0, 32).unwrap();
    assert_eq!(files.open_count(), 1);
    // A file closed that way opens again with what was written.
    assert!(files.get(&dir, -1, -33).unwrap().has_chunk(31, 31));
    files.close_all();
    assert_eq!(files.open_count(), 0);
}
