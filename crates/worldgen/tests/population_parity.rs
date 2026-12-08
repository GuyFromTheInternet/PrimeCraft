//! Population, the features and the Konsent against b1.7.3's own (PrimeCraft's Java game), from
//! tests/data/population.bin.gz. Regenerate it with
//!
//! ```sh
//! "C:/Program Files/Java/jdk-25/bin/java.exe" -cp D:/Downoloads/MinecraftMod/minecraft/bin \
//!     tools/java-ref/PopRef.java data crates/worldgen/tests/data
//! ```
//!
//! PopRef.java describes the file. It holds, from the Java game:
//!
//! - **Population scenes**: areas made x-major with b1.7.3's light drained after each chunk, every chunk populated as
//!   the population rule said, in the overworld (forest, desert, taiga and tundra, swamp; three seeds), the Nether,
//!   the sky, a flat world and over a Konsent site, made both as the single-player game made it (a read of a missing
//!   chunk makes it) and as the dedicated server did. For every chunk made, in order: hashes of its blocks, data,
//!   heightmap and light, whether it is populated, and its block entities (the spawner's mob, the chests' loot); and
//!   the state the level's random and the level source's random were left in.
//! - **Features alone** on unpopulated terrain, each at spots of its own with a random of its own: per try, whether it
//!   placed and the random's state after; then the chunks.
//! - **The Konsent's planned sites** of three seeds over 8 × 8 regions, and `nearest` answers.
//! - **Konsent buildings** on flat ground, built whole or chunk by chunk, block for block.
//! - **Saplings' trees**: each tree kind with the level's random, as the sapling hook places them, and saplings grown
//!   by `Sapling.growTree` through the hook.
//!
//! A difference is reported with what differs. With `PC_POP_DUMP=<dir>` set, the scene tests write the port's
//! chunks whole to `<dir>/rust_<scene>.bin.gz`, laid out as `PopRef.java dump <scene> <dir>` writes Java's.

mod common;

use common::Input;
use pc_core::JavaRandom;
use pc_world::biome::TreeKind;
use pc_world::block::sapling::SaplingBlock;
use pc_world::block_entity::chest::ChestBlockEntity;
use pc_world::block_entity::mob_spawner::MobSpawnerBlockEntity;
use pc_world::chunk::LevelChunk;
use pc_world::dimension::flat::FlatLayers;
use pc_world::dimension::{Dimension, DimensionKind};
use pc_world::ids::block;
use pc_world::level::{Level, LevelInfo};
use pc_world::light::LightMode;
use pc_worldgen::feature::{
    BasicTree, BirchFeature, CactusFeature, ClayFeature, DeadBushFeature, Feature, FlowerFeature, HellFireFeature,
    HellPortalFeature, HellSpringFeature, LakeFeature, LightGemFeature, MonsterRoomFeature, OreFeature, PineFeature,
    PumpkinFeature, ReedsFeature, SpringFeature, SpruceFeature, TallgrassFeature, TreeFeature, grow_tree,
};
use pc_worldgen::structure::KonsentBuilding;
use pc_worldgen::{LevelGenerator, MissingChunks};
use std::io::Write;
use std::sync::{Arc, Mutex, OnceLock};

const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/population.bin.gz");

// ---- The file -------------------------------------------------------------------------------------------------

/// A block entity as the file has it: position, id, then the spawner's mob or the chest's items (slot, id, count,
/// aux).
#[derive(Clone, Debug, PartialEq, Eq)]
struct BlockEntityState {
    pos: (i32, i32, i32),
    id: String,
    mob: Option<String>,
    items: Vec<(u8, i32, i32, i32)>,
}

/// A chunk as the file has it: FNV-1a hashes of blocks, data, heightmap, sky and block light, whether it is
/// populated, and its block entities sorted by position.
#[derive(Clone, Debug, PartialEq, Eq)]
struct ChunkState {
    hashes: [u64; 5],
    populated: bool,
    block_entities: Vec<BlockEntityState>,
}

const PARTS: [&str; 5] = ["blocks", "data", "heightmap", "sky light", "block light"];

struct SceneData {
    name: String,
    dimension: i32,
    seed: i64,
    cascade: bool,
    sky_darken: i32,
    area: [i32; 4],
    made: Vec<(i32, i32, ChunkState)>,
    level_random: i64,
    source_random: Option<i64>,
}

struct Try {
    pos: (i32, i32, i32),
    placed: bool,
    random: i64,
}

struct FeatureData {
    name: String,
    dimension: i32,
    seed: i64,
    area: [i32; 4],
    random_seed: i64,
    tries: Vec<Try>,
    chunks: Vec<ChunkState>,
    level_random: i64,
}

struct Site {
    origin: (i32, i32, i32),
    rotation: i32,
    seed: i64,
    bounds: [i32; 4],
}

/// A `nearest(x, z, regions)` query and the origin (x, z) of the site Java found.
type Nearest = ([i32; 3], Option<(i32, i32)>);

struct SitesData {
    seed: i64,
    regions: [i32; 4],
    sites: Vec<Option<Site>>,
    nearest: Vec<Nearest>,
}

struct BuildingData {
    name: String,
    origin: [i32; 4],
    seed: i64,
    area: [i32; 4],
    builds: Vec<[i32; 4]>,
    chunks: Vec<ChunkState>,
}

struct SaplingTry {
    kind: i32,
    pos: (i32, i32, i32),
    placed: bool,
    random: i64,
}

struct SaplingData {
    seed: i64,
    area: [i32; 4],
    tries: Vec<SaplingTry>,
    chunks: Vec<ChunkState>,
}

#[derive(Default)]
struct Data {
    scenes: Vec<SceneData>,
    features: Vec<FeatureData>,
    sites: Vec<SitesData>,
    buildings: Vec<BuildingData>,
    saplings: Vec<SaplingData>,
}

fn ints4(input: &mut Input) -> [i32; 4] {
    std::array::from_fn(|_| input.int())
}

fn chunk_count(area: [i32; 4]) -> usize {
    ((area[2] - area[0] + 1) * (area[3] - area[1] + 1)) as usize
}

fn read_chunk(input: &mut Input) -> ChunkState {
    let hashes = std::array::from_fn(|_| input.long() as u64);
    let populated = input.bool();
    let n = input.int();
    let block_entities = (0..n)
        .map(|_| {
            let pos = (input.int(), input.int(), input.int());
            let id = input.utf();
            let mut state = BlockEntityState { pos, id, mob: None, items: Vec::new() };
            match state.id.as_str() {
                "MobSpawner" => state.mob = Some(input.utf()),
                "Chest" => {
                    let n = input.int();
                    state.items = (0..n).map(|_| (input.byte(), input.int(), input.int(), input.int())).collect();
                }
                _ => {}
            }
            state
        })
        .collect();
    ChunkState { hashes, populated, block_entities }
}

fn data() -> &'static Data {
    static DATA_ONCE: OnceLock<Data> = OnceLock::new();
    DATA_ONCE.get_or_init(|| {
        let mut input = Input::open(DATA);
        assert_eq!(input.take(8), b"PCPOP001");
        let mut data = Data::default();
        loop {
            match input.byte() {
                0 => break,
                1 => {
                    let name = input.utf();
                    let dimension = input.int();
                    let seed = input.long();
                    let cascade = input.bool();
                    let sky_darken = input.int();
                    let area = ints4(&mut input);
                    let n = input.int();
                    let made = (0..n).map(|_| (input.int(), input.int(), read_chunk(&mut input))).collect();
                    let level_random = input.long();
                    let has_source_random = input.bool();
                    let source_random = input.long();
                    data.scenes.push(SceneData {
                        name,
                        dimension,
                        seed,
                        cascade,
                        sky_darken,
                        area,
                        made,
                        level_random,
                        source_random: has_source_random.then_some(source_random),
                    });
                }
                2 => {
                    let name = input.utf();
                    let dimension = input.int();
                    let seed = input.long();
                    let area = ints4(&mut input);
                    let random_seed = input.long();
                    let n = input.int();
                    let tries = (0..n)
                        .map(|_| Try {
                            pos: (input.int(), input.int(), input.int()),
                            placed: input.bool(),
                            random: input.long(),
                        })
                        .collect();
                    let chunks = (0..chunk_count(area)).map(|_| read_chunk(&mut input)).collect();
                    let level_random = input.long();
                    data.features.push(FeatureData {
                        name,
                        dimension,
                        seed,
                        area,
                        random_seed,
                        tries,
                        chunks,
                        level_random,
                    });
                }
                3 => {
                    let seed = input.long();
                    let regions = ints4(&mut input);
                    let sites = (0..chunk_count(regions))
                        .map(|_| {
                            input.bool().then(|| Site {
                                origin: (input.int(), input.int(), input.int()),
                                rotation: input.int(),
                                seed: input.long(),
                                bounds: ints4(&mut input),
                            })
                        })
                        .collect();
                    let n = input.int();
                    let nearest = (0..n)
                        .map(|_| {
                            let query = [input.int(), input.int(), input.int()];
                            (query, input.bool().then(|| (input.int(), input.int())))
                        })
                        .collect();
                    data.sites.push(SitesData { seed, regions, sites, nearest });
                }
                4 => {
                    let name = input.utf();
                    let origin = ints4(&mut input);
                    let seed = input.long();
                    let area = ints4(&mut input);
                    let n = input.int();
                    let builds = (0..n).map(|_| ints4(&mut input)).collect();
                    let chunks = (0..chunk_count(area)).map(|_| read_chunk(&mut input)).collect();
                    data.buildings.push(BuildingData { name, origin, seed, area, builds, chunks });
                }
                5 => {
                    let _name = input.utf();
                    let seed = input.long();
                    let area = ints4(&mut input);
                    let n = input.int();
                    let tries = (0..n)
                        .map(|_| SaplingTry {
                            kind: input.int(),
                            pos: (input.int(), input.int(), input.int()),
                            placed: input.bool(),
                            random: input.long(),
                        })
                        .collect();
                    let chunks = (0..chunk_count(area)).map(|_| read_chunk(&mut input)).collect();
                    data.saplings.push(SaplingData { seed, area, tries, chunks });
                }
                tag => panic!("section {tag}"),
            }
        }
        data
    })
}

// ---- The port's side ------------------------------------------------------------------------------------------

fn fnv(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

fn chunk_state(chunk: &LevelChunk) -> ChunkState {
    let flat = chunk.to_flat();
    let hashes =
        [fnv(&flat.blocks), fnv(&flat.data), fnv(&chunk.heightmap), fnv(&flat.sky_light), fnv(&flat.block_light)];
    let mut block_entities: Vec<BlockEntityState> = chunk
        .block_entities
        .iter()
        .map(|(_, be)| {
            let base = be.base();
            let mut state = BlockEntityState {
                pos: (base.x, base.y, base.z),
                id: be.save_id().to_owned(),
                mob: None,
                items: Vec::new(),
            };
            if let Some(spawner) = be.as_any().downcast_ref::<MobSpawnerBlockEntity>() {
                state.mob = Some(spawner.get_entity_id().to_owned());
            }
            if let Some(chest) = be.as_any().downcast_ref::<ChestBlockEntity>() {
                for slot in 0..chest.get_container_size() {
                    if let Some(item) = chest.get_item(slot) {
                        state.items.push((slot as u8, item.id, item.count, item.get_aux_value()));
                    }
                }
            }
            state
        })
        .collect();
    block_entities.sort_by_key(|b| b.pos);
    ChunkState { hashes, populated: chunk.terrain_populated, block_entities }
}

/// What differs between the port's chunk and Java's, or `None`.
fn compare(what: &str, ours: &ChunkState, theirs: &ChunkState) -> Option<String> {
    if ours == theirs {
        return None;
    }
    let mut parts: Vec<String> =
        (0..5).filter(|&i| ours.hashes[i] != theirs.hashes[i]).map(|i| PARTS[i].to_owned()).collect();
    if ours.populated != theirs.populated {
        parts.push(format!("populated {} (Java {})", ours.populated, theirs.populated));
    }
    if ours.block_entities != theirs.block_entities {
        parts.push(format!("block entities {:?} (Java {:?})", ours.block_entities, theirs.block_entities));
    }
    Some(format!("{what}: {}", parts.join(", ")))
}

fn dimension_kind(code: i32) -> DimensionKind {
    match code {
        0 => DimensionKind::Normal,
        -1 => DimensionKind::Hell,
        1 => DimensionKind::Sky,
        2 => DimensionKind::Flat(FlatLayers::default_layers()),
        d => panic!("dimension {d}"),
    }
}

/// A level as PopRef's: b1.7.3's light, the level's random seeded with the level's seed.
fn new_level(dimension: i32, seed: i64) -> (Level, LevelGenerator) {
    new_level_lit(dimension, seed, LightMode::B173)
}

fn new_level_lit(dimension: i32, seed: i64, light: LightMode) -> (Level, LevelGenerator) {
    let mut level = Level::new(LevelInfo::new(seed, "ref"), dimension_kind(dimension));
    level.set_light_mode(light);
    level.random = JavaRandom::new(seed);
    let generator = LevelGenerator::new(&level.dimension, seed);
    (level, generator)
}

fn drain(level: &mut Level) {
    while level.update_lights() {}
}

/// PopRef's `create` without population: the chunk is made, put in, lit round its faced lights, loaded and marked
/// populated so that nothing populates it.
fn make_unpopulated(level: &mut Level, generator: &mut LevelGenerator, area: [i32; 4]) {
    for cx in area[0]..=area[2] {
        for cz in area[1]..=area[3] {
            let chunk = generator.make_chunk(level, cx, cz);
            level.insert_chunk(chunk);
            level.get_chunk_mut(cx, cz).expect("in").light_lava();
            level.relight_faced_lights(cx, cz);
            level.load_chunk(cx, cz);
            level.get_chunk_mut(cx, cz).expect("in").terrain_populated = true;
            drain(level);
        }
    }
}

/// Compares the area's chunks, x-major, with Java's.
fn compare_area(level: &Level, area: [i32; 4], theirs: &[ChunkState], what: &str, out: &mut Vec<String>) {
    let mut i = 0;
    for cx in area[0]..=area[2] {
        for cz in area[1]..=area[3] {
            let ours = chunk_state(level.get_chunk(cx, cz).expect("made"));
            out.extend(compare(&format!("{what} chunk ({cx}, {cz})"), &ours, &theirs[i]));
            i += 1;
        }
    }
}

/// The next `nextLong()` of a random, leaving it as it is.
fn peek(random: &JavaRandom) -> i64 {
    random.clone().next_long()
}

// ---- Population scenes ----------------------------------------------------------------------------------------

/// Writes the chunks whole, in the order made, as `PopRef.java dump` does.
fn dump(dir: &str, name: &str, level: &Level, made: &[(i32, i32)]) {
    let file = std::fs::File::create(format!("{dir}/rust_{name}.bin.gz")).expect("dump file");
    let mut out = flate2::write::GzEncoder::new(file, flate2::Compression::fast());
    out.write_all(&(made.len() as i32).to_be_bytes()).unwrap();
    for &(cx, cz) in made {
        let chunk = level.get_chunk(cx, cz).expect("made");
        let flat = chunk.to_flat();
        out.write_all(&cx.to_be_bytes()).unwrap();
        out.write_all(&cz.to_be_bytes()).unwrap();
        for part in [&flat.blocks[..], &flat.data, &chunk.heightmap, &flat.sky_light, &flat.block_light] {
            out.write_all(part).unwrap();
        }
    }
    out.finish().unwrap();
}

fn run_scene(name: &str) -> Vec<String> {
    run_scene_lit(name, LightMode::B173)
}

/// Makes a scene and compares it with Java's. With the engine's light only what population placed is compared: the
/// blocks, their data and the block entities, the order the chunks were made in and the randoms' states.
fn run_scene_lit(name: &str, light: LightMode) -> Vec<String> {
    let scene = data().scenes.iter().find(|s| s.name == name).unwrap_or_else(|| panic!("no scene {name}"));
    let (mut level, mut generator) = new_level_lit(scene.dimension, scene.seed, light);
    level.sky_darken = scene.sky_darken;
    generator.missing_chunks = if scene.cascade { MissingChunks::Create } else { MissingChunks::Air };
    // The loader is asked first for every chunk made, so it sees the order they are made in.
    let made = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&made);
    generator.load = Some(Box::new(move |_, x, z| {
        seen.lock().unwrap().push((x, z));
        None
    }));
    let [x0, z0, x1, z1] = scene.area;
    for cx in x0..=x1 {
        for cz in z0..=z1 {
            generator.create_chunk(&mut level, cx, cz);
            drain(&mut level);
        }
    }

    let made = made.lock().unwrap().clone();
    if let Ok(dir) = std::env::var("PC_POP_DUMP") {
        dump(&dir, name, &level, &made);
    }
    let mut out = Vec::new();
    let theirs: Vec<(i32, i32)> = scene.made.iter().map(|&(x, z, _)| (x, z)).collect();
    if made != theirs {
        out.push(format!("chunks made in another order: {made:?}, Java {theirs:?}"));
    }
    for (x, z, state) in &scene.made {
        match level.get_chunk(*x, *z) {
            Some(chunk) => {
                let mut ours = chunk_state(chunk);
                if light == LightMode::Engine {
                    ours.hashes[2..].copy_from_slice(&state.hashes[2..]);
                }
                out.extend(compare(&format!("{name} chunk ({x}, {z})"), &ours, state));
            }
            None => out.push(format!("chunk ({x}, {z}) not made")),
        }
    }
    if peek(&level.random) != scene.level_random {
        out.push("the level's random is left in another state".to_owned());
    }
    if let Some(source_random) = scene.source_random
        && peek(generator.random_mut()) != source_random
    {
        out.push("the level source's random is left in another state".to_owned());
    }
    out
}

fn assert_scene(name: &str) {
    let out = run_scene(name);
    assert!(out.is_empty(), "{name}: {} differences:\n{}", out.len(), out.join("\n"));
}

#[test]
fn forest_is_populated_as_b173_populated_it() {
    assert_scene("forest_42");
}

#[test]
fn desert_is_populated_as_b173_populated_it() {
    assert_scene("desert_42");
}

#[test]
fn taiga_and_tundra_are_populated_as_b173_populated_them() {
    assert_scene("taiga_tundra");
}

#[test]
fn swamp_is_populated_as_b173_populated_it() {
    assert_scene("swamp_12345");
}

#[test]
fn nether_is_populated_as_b173_populated_it() {
    assert_scene("nether_42");
}

#[test]
fn sky_is_populated_as_b173_populated_it() {
    assert_scene("sky_42");
}

#[test]
fn flat_world_is_not_populated() {
    assert_scene("flat");
}

#[test]
fn konsent_site_is_built_as_the_single_player_game_built_it() {
    assert_scene("konsent_create");
}

#[test]
fn konsent_site_is_built_as_the_dedicated_server_built_it() {
    assert_scene("konsent_air");
}

/// b1.7.3's light differs from the engine's in places (stale light it never fixed). Population reads the light in
/// two places: a lake's shore turns to grass where the sky reaches it, and flowers, grass and mushrooms are placed only
/// where they could stay, which wants light. So the light can change what is placed, but not the random draws.
///
/// Over these scenes (some 400 chunks) it changes one block: under the engine's light a tall grass at
/// (-595, 63, -410) in the desert finds the light it needs, where b1.7.3 left the place too dark.
#[test]
fn the_engine_light_changes_one_populated_block() {
    let mut out = Vec::new();
    for scene in &data().scenes {
        out.extend(run_scene_lit(&scene.name, LightMode::Engine));
    }
    assert_eq!(out, ["desert_42 chunk (-38, -26): blocks, data"], "what the engine's light changes");
}

// ---- Features alone -------------------------------------------------------------------------------------------

/// The feature a name in the file stands for: the feature's name, then its arguments, separated by colons.
fn feature(name: &str) -> Box<dyn Feature> {
    let parts: Vec<&str> = name.split(':').collect();
    let arg = |i: usize| parts[i].parse::<i32>().expect("argument");
    match parts[0] {
        "tree" => Box::new(TreeFeature),
        "basic_tree" => {
            // As population makes it.
            let mut tree = BasicTree::new();
            tree.init(1.0, 1.0, 1.0);
            Box::new(tree)
        }
        "birch" => Box::new(BirchFeature),
        "pine" => Box::new(PineFeature),
        "spruce" => Box::new(SpruceFeature),
        "flower" => Box::new(FlowerFeature::new(arg(1))),
        "tallgrass" => Box::new(TallgrassFeature::new(arg(1), arg(2))),
        "dead_bush" => Box::new(DeadBushFeature::new(arg(1))),
        "reeds" => Box::new(ReedsFeature),
        "cactus" => Box::new(CactusFeature),
        "pumpkin" => Box::new(PumpkinFeature),
        "ore" => Box::new(OreFeature::new(arg(1), arg(2))),
        "clay" => Box::new(ClayFeature::new(arg(1))),
        "lake" => Box::new(LakeFeature::new(arg(1))),
        "spring" => Box::new(SpringFeature::new(arg(1))),
        "hell_spring" => Box::new(HellSpringFeature::new(arg(1))),
        "monster_room" => Box::new(MonsterRoomFeature),
        "hell_fire" => Box::new(HellFireFeature),
        "light_gem" => Box::new(LightGemFeature),
        "hell_portal" => Box::new(HellPortalFeature),
        other => panic!("feature {other}"),
    }
}

fn run_feature(f: &FeatureData) -> Vec<String> {
    let (mut level, mut generator) = new_level(f.dimension, f.seed);
    make_unpopulated(&mut level, &mut generator, f.area);
    let mut random = JavaRandom::new(f.random_seed);
    let mut out = Vec::new();
    let mut placed = 0;
    for (i, t) in f.tries.iter().enumerate() {
        let (x, y, z) = t.pos;
        let ok = feature(&f.name).place(&mut level, &mut random, x, y, z);
        drain(&mut level);
        placed += ok as usize;
        if ok != t.placed || peek(&random) != t.random {
            out.push(format!(
                "{} try {i} at ({x}, {y}, {z}): placed {ok} (Java {}), random {}",
                f.name,
                t.placed,
                if peek(&random) == t.random { "the same" } else { "differs" }
            ));
            break;
        }
    }
    compare_area(&level, f.area, &f.chunks, &f.name, &mut out);
    if peek(&level.random) != f.level_random {
        out.push(format!("{}: the level's random is left in another state", f.name));
    }
    assert!(placed > 0 || !out.is_empty(), "{}: no try placed anything, so the test proves little", f.name);
    out
}

#[test]
fn each_feature_alone_places_as_b173_placed_it() {
    let features = &data().features;
    assert!(features.len() >= 20);
    let mut out = Vec::new();
    for f in features {
        out.extend(run_feature(f));
    }
    assert!(out.is_empty(), "{} differences:\n{}", out.len(), out.join("\n"));
}

// ---- The Konsent ----------------------------------------------------------------------------------------------

#[test]
fn konsent_sites_are_planned_as_b173_planned_them() {
    let mut out = Vec::new();
    let mut found = 0;
    for s in &data().sites {
        let mut generator = LevelGenerator::new(&Dimension::new(DimensionKind::Normal, s.seed), s.seed);
        let (sites, terrain) = generator.konsent_sites().expect("the overworld has sites");
        let [rx0, rz0, rx1, rz1] = s.regions;
        let mut i = 0;
        for rx in rx0..=rx1 {
            for rz in rz0..=rz1 {
                let ours = sites.site(terrain, rx, rz).map(|b| Site {
                    origin: (b.world_x(0, 0), b.base_y(), b.world_z(0, 0)),
                    rotation: b.rotation(),
                    seed: b.seed(),
                    bounds: b.bounds(),
                });
                let theirs = &s.sites[i];
                i += 1;
                let same = match (&ours, theirs) {
                    (None, None) => true,
                    (Some(a), Some(b)) => {
                        a.origin == b.origin && a.rotation == b.rotation && a.seed == b.seed && a.bounds == b.bounds
                    }
                    _ => false,
                };
                found += theirs.is_some() as usize;
                if !same {
                    out.push(format!("seed {} region ({rx}, {rz}) planned otherwise", s.seed));
                }
            }
        }
        for &([x, z, regions], theirs) in &s.nearest {
            let ours = sites.nearest(terrain, x, z, regions).map(|b| (b.world_x(0, 0), b.world_z(0, 0)));
            if ours != theirs {
                out.push(format!("seed {} nearest({x}, {z}, {regions}): {ours:?}, Java {theirs:?}", s.seed));
            }
        }
    }
    assert!(found >= 3, "too few sites to prove much: {found}");
    assert!(out.is_empty(), "{} differences:\n{}", out.len(), out.join("\n"));
}

#[test]
fn konsent_buildings_are_built_block_for_block() {
    let mut out = Vec::new();
    for b in &data().buildings {
        let (mut level, mut generator) = new_level(2, 42);
        make_unpopulated(&mut level, &mut generator, b.area);
        let [x, y, z, rotation] = b.origin;
        let building = KonsentBuilding::new(x, y, z, rotation, b.seed);
        for &[x0, z0, x1, z1] in &b.builds {
            building.build(&mut level, x0, z0, x1, z1);
            drain(&mut level);
        }
        compare_area(&level, b.area, &b.chunks, &b.name, &mut out);
    }
    assert!(out.is_empty(), "{} differences:\n{}", out.len(), out.join("\n"));
}

// ---- Saplings -------------------------------------------------------------------------------------------------

fn tree_kind(kind: i32) -> TreeKind {
    match kind {
        0 => TreeKind::Tree,
        1 => TreeKind::BasicTree,
        2 => TreeKind::Birch,
        3 => TreeKind::Pine,
        4 => TreeKind::Spruce,
        k => panic!("tree kind {k}"),
    }
}

#[test]
fn the_sapling_hook_grows_each_tree_as_b173_grew_it() {
    let mut out = Vec::new();
    for s in &data().saplings {
        let (mut level, mut generator) = new_level(2, s.seed);
        level.tree_grower = Some(grow_tree);
        make_unpopulated(&mut level, &mut generator, s.area);
        let sapling = SaplingBlock::new(block::SAPLING);
        let mut kinds_placed = [false; 5];
        for (i, t) in s.tries.iter().enumerate() {
            let (x, y, z) = t.pos;
            let placed = if t.kind >= 10 {
                level.set_tile_and_data(x, y, z, block::SAPLING, t.kind - 10);
                sapling.grow_tree(&mut level, x, y, z);
                level.get_tile(x, y, z) != block::SAPLING
            } else {
                let placed = grow_tree(&mut level, tree_kind(t.kind), x, y, z);
                kinds_placed[t.kind as usize] |= placed;
                placed
            };
            drain(&mut level);
            if placed != t.placed || peek(&level.random) != t.random {
                out.push(format!("try {i} (kind {}) at ({x}, {y}, {z}): placed {placed} (Java {})", t.kind, t.placed));
                break;
            }
        }
        assert_eq!(kinds_placed, [true; 5], "every tree kind should have grown");
        compare_area(&level, s.area, &s.chunks, "sapling", &mut out);
    }
    assert!(!data().saplings.is_empty());
    assert!(out.is_empty(), "{} differences:\n{}", out.len(), out.join("\n"));
}
