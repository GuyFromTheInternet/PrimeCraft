//! Natural spawning against the Java `MobSpawner`: the entity tests' terrain in levels of several seeds, by day and
//! night, in the overworld and the nether, round one or two players. Each tick's count, every mob added (kind, place,
//! turn, rider, a sheep's colour) and the level random after; then a player in bed and `spawnNearSleepers`: the
//! sleeping result, the mob that wakes the player, and where the player stands after.
//!
//! The scenes run in one go with one [`MobSpawner`], as Java's static set of chunks carried its table from one scene
//! to the next.
//!
//! Regenerate the data with (see tools/java-ref/EntityRef.java, and build the agent as its header says):
//!
//! ```sh
//! JAVA="C:/Program Files/Java/jdk-25/bin/java.exe"
//! CP="D:/Downoloads/MinecraftMod/minecraft/bin;target/entityref/agent.jar"
//! "$JAVA" -javaagent:target/entityref/agent.jar -cp "$CP" tools/java-ref/EntityRef.java spawner \
//!   | gzip -9n > crates/world/tests/data/mob_spawner.txt.gz
//! ```
//!
//! Lines: `level seed dimension randomSeed skyDarken spawnX spawnY spawnZ`, `player x y z`, `tick count`, `m id kind x y z yRot
//! ridingId colour` for each entity added, `rand nextLong`, `bed x y z` (its foot, facing +z), `sleep result` (the
//! first player's `startSleepInBed` on the bed's head, as an ordinal), `sleepers result` and `p id x y z sleeping`.

mod common;
#[path = "common/entity_terrain.rs"]
#[allow(dead_code)]
mod entity_terrain;

use common::{Mismatches, V, b, d, f, read_gz, s};
use entity_terrain::{obstacles, terrain};
use pc_core::pos::BlockPos;
use pc_core::randoms;
use pc_world::chunk::LevelChunk;
use pc_world::dimension::DimensionKind;
use pc_world::entity::animal::Sheep;
use pc_world::entity::player::player::player_start_sleep_in_bed;
use pc_world::entity::{Entity, EntityKind, Mob, Player, PlayerBase, entity_io};
use pc_world::ids::block as tile;
use pc_world::level::mob_spawner::spawn_near_sleepers;
use pc_world::level::{Level, LevelInfo, MobSpawner};

/// `EntityRef.RefPlayer`: a player that only stands there, with no input and nothing in its hands.
struct RefPlayer {
    player: PlayerBase,
}

pc_world::entity_deref!(RefPlayer, player, PlayerBase);

impl Entity for RefPlayer {
    pc_world::entity_common!(EntityKind::Player);
    pc_world::entity_as_player!();
}

impl Mob for RefPlayer {
    pc_world::mob_common!();
}

impl Player for RefPlayer {
    fn player(&self) -> &PlayerBase {
        &self.player
    }

    fn player_mut(&mut self) -> &mut PlayerBase {
        &mut self.player
    }

    fn prepare_for_tick(&mut self, _level: &mut Level) {}
}

/// `EntityRef.buildLevel(seed, dimension)`.
fn build_level(seed: i64, dimension: i32) -> Level {
    let obstacles = obstacles();
    let kind = if dimension == -1 { DimensionKind::Hell } else { DimensionKind::Normal };
    let mut level = Level::new(LevelInfo::new(seed, "ref"), kind);
    for cx in -3..=3 {
        for cz in -3..=3 {
            level.insert_chunk(Box::new(LevelChunk::from_blocks(cx, cz, &terrain(&obstacles, cx, cz))));
            level.recalc_heightmap(cx, cz);
        }
    }
    level.difficulty = 2;
    level.random.set_seed(4242);
    level
}

/// The `m` lines for the entities added since the first `seen`, as `EntityRef.added` prints them.
fn added(level: &Level, seen: usize) -> Vec<Vec<V>> {
    level.entities.order[seen..]
        .iter()
        .map(|&id| {
            let e = level.entities.get(id).expect("an entity in the order");
            let base = e.base();
            let colour = match e.downcast_ref::<Sheep>() {
                Some(sheep) => s(sheep.get_color()),
                None => s("-"),
            };
            vec![
                s("m"),
                s(id.0),
                s(entity_io::get_encode_id(e.kind()).unwrap_or("?")),
                d(base.x),
                d(base.y),
                d(base.z),
                f(base.y_rot),
                s(base.riding.map_or(-1, |r| r.0 as i64)),
                colour,
            ]
        })
        .collect()
}

#[test]
fn spawning_matches_java() {
    let data = read_gz("mob_spawner.txt.gz");
    let mut m = Mismatches { list: Vec::new(), count: 0, checked: 0 };
    let mut spawner = MobSpawner::new();
    let mut level: Option<Level> = None;
    let mut scene = String::new();
    // The `m` lines Rust expects next, and how many entities have been printed.
    let mut expected: std::collections::VecDeque<Vec<V>> = Default::default();
    let mut seen = 0;
    let mut mobs = 0;
    let mut bed = BlockPos::new(0, 0, 0);
    for line in data.lines() {
        let t: Vec<&str> = line.split(' ').collect();
        let ctx = format!("{scene}: {line:.80}");
        if t[0] != "m"
            && let Some(left) = expected.pop_front()
        {
            m.note(format!(
                "{ctx}: rust also added {}",
                left.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(" ")
            ));
            expected.clear();
        }
        let p = |i: usize| t[i].parse::<f64>().unwrap();
        let n = |i: usize| t[i].parse::<i32>().unwrap();
        match t[0] {
            "level" => {
                scene = line.to_owned();
                let mut l = build_level(t[1].parse().unwrap(), n(2));
                l.random.set_seed(t[3].parse().unwrap());
                l.sky_darken = n(4);
                l.set_spawn_pos(BlockPos::new(n(5), n(6), n(7)));
                randoms::set_exact(true);
                seen = l.entities.order.len();
                level = Some(l);
            }
            "player" => {
                let level = level.as_mut().unwrap();
                let mut player = RefPlayer { player: PlayerBase::new(level, "ref") };
                player.move_to(p(1), p(2), p(3), 0.0, 0.0);
                level.add_entity(Box::new(player));
                seen = level.entities.order.len();
            }
            "tick" => {
                let level = level.as_mut().unwrap();
                let count = spawner.tick(level, true, true);
                m.whole(&ctx, &t[1..], &[s(count)]);
                expected.extend(added(level, seen));
                seen = level.entities.order.len();
            }
            "m" => {
                mobs += 1;
                match expected.pop_front() {
                    Some(rust) => m.whole(&ctx, &t, &rust),
                    None => m.note(format!("{ctx}: rust added nothing more")),
                }
            }
            "rand" => {
                let level = level.as_mut().unwrap();
                m.whole(&ctx, &t[1..], &[s(level.random.next_long())]);
            }
            "bed" => {
                let level = level.as_mut().unwrap();
                bed = BlockPos::new(n(1), n(2), n(3));
                level.set_tile_and_data_no_update(bed.x, bed.y, bed.z, tile::BED, 0);
                level.set_tile_and_data_no_update(bed.x, bed.y, bed.z + 1, tile::BED, 8);
            }
            "sleep" => {
                let level = level.as_mut().unwrap();
                let first = level.players[0];
                let mut result = None;
                level.with_entity(first, |e, level| {
                    let player = e.as_player_mut().expect("a player");
                    result = Some(player_start_sleep_in_bed(player, level, bed.x, bed.y, bed.z + 1));
                });
                m.whole(&ctx, &t[1..], &[s(result.unwrap() as i32)]);
            }
            "sleepers" => {
                let level = level.as_mut().unwrap();
                let result = spawn_near_sleepers(level);
                m.whole(&ctx, &t[1..], &[b(result)]);
                expected.extend(added(level, seen));
                seen = level.entities.order.len();
            }
            "p" => {
                let level = level.as_mut().unwrap();
                let id = pc_core::EntityId(t[1].parse().unwrap());
                let e = level.entities.get(id).expect("the player");
                let sleeping = e.as_player().expect("a player").player().is_sleeping();
                let base = e.base();
                m.whole(&ctx, &t[1..], &[s(id.0), d(base.x), d(base.y), d(base.z), b(sleeping)]);
            }
            other => panic!("unknown line {other}"),
        }
    }
    assert!(mobs > 200, "only {mobs} mobs in the data");
    m.finish("spawning");
}
