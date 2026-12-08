//! Benchmark of explosions and natural spawning (WP11b), against the Java game doing the same work.
//!
//! ```sh
//! cargo bench -p pc-world --bench explode_spawn [-- <rounds>]
//! ```
//!
//! The Java game's numbers come from `tools/java-ref/EntityRef.java benchexplode <rounds>`, which does the same:
//! - explosions: TNT's blast (r 4) on the entity tests' terrain, at 81 places 12 blocks apart on the floor, the whole
//!   blast (`Level.explode`: rays, entities, sound, drops, blocks removed); `<rounds>` levels to warm up, then
//!   `<rounds>` timed;
//! - spawning: the spawner test's night scene (seed 42, one player), `MobSpawner.tick` 100 times from no mobs;
//!   `<rounds>` scenes to warm up, then `<rounds>` timed.
//!
//! Both run in an exact run, so both draw the same randoms and do the same work: the sum of the blocks left and of
//! the mobs' places must be the same in both.

#[path = "../tests/common/entity_terrain.rs"]
mod entity_terrain;

use entity_terrain::{build_level, obstacles, terrain};
use pc_core::pos::BlockPos;
use pc_core::randoms;
use pc_world::chunk::LevelChunk;
use pc_world::dimension::DimensionKind;
use pc_world::entity::{Entity, EntityKind, Mob, Player, PlayerBase};
use pc_world::level::{Level, LevelInfo, MobSpawner};
use std::time::Instant;

/// `EntityRef.RefPlayer`: a player that only stands there.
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

/// `EntityRef.buildLevel(seed, 0)`.
fn build_level_of_seed(seed: i64) -> Level {
    let obstacles = obstacles();
    let mut level = Level::new(LevelInfo::new(seed, "ref"), DimensionKind::Normal);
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

fn main() {
    let rounds: i32 = std::env::args().skip(1).find_map(|a| a.parse().ok()).unwrap_or(20);

    let mut blast_time = 0.0;
    let mut blasts = 0;
    let mut block_sum = 0i64;
    for round in -rounds..rounds {
        randoms::set_exact(true);
        let mut level = build_level();
        randoms::set_exact(true);
        let start = Instant::now();
        for x in (-48..=48).step_by(12) {
            for z in (-48..=48).step_by(12) {
                level.explode(None, x as f64 + 0.5, 64.5, z as f64 + 0.5, 4.0, false);
            }
        }
        let t = start.elapsed().as_secs_f64();
        if round >= 0 {
            blast_time += t;
            blasts += 81;
        }
        block_sum = 0;
        for x in -56..56 {
            for z in -56..56 {
                for y in 55..70 {
                    block_sum += level.get_tile(x, y, z) as i64 * (x * 31 + z * 17 + y) as i64;
                }
            }
        }
    }
    println!("rust explosion: {:.1} us per blast, blocks {block_sum}", blast_time * 1e6 / blasts as f64);

    let mut tick_time = 0.0;
    let mut ticks = 0;
    let mut places = 0.0;
    let mut spawner = MobSpawner::new();
    for round in -rounds..rounds {
        randoms::set_exact(true);
        let mut level = build_level_of_seed(42);
        level.sky_darken = 11;
        level.set_spawn_pos(BlockPos::new(1000, 64, 1000));
        randoms::set_exact(true);
        let mut player = RefPlayer { player: PlayerBase::new(&level, "ref") };
        player.move_to(20.5, 64.0, -20.5, 0.0, 0.0);
        level.add_entity(Box::new(player));
        let start = Instant::now();
        for _ in 0..100 {
            spawner.tick(&mut level, true, true);
        }
        let t = start.elapsed().as_secs_f64();
        if round >= 0 {
            tick_time += t;
            ticks += 100;
        }
        places = 0.0;
        for &id in &level.entities.order {
            let b = level.entities.get(id).unwrap().base();
            places += b.x + b.y + b.z;
        }
    }
    println!("rust spawning: {:.1} us per tick, places {places}", tick_time * 1e6 / ticks as f64);
}
