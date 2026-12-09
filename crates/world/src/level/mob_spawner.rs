//! Natural mob spawning: the packs that appear in the chunks round the players each tick, and the monster that wakes
//! a sleeping player (Java: `net.minecraft.world.level.MobSpawner`).
//!
//! [`MobSpawner::tick`] is what the server's level calls each tick, as Java's `Level.tick` called
//! `MobSpawner.tick(this, this.spawnEnemies, this.spawnFriendlies)`, after the sleepers and before the chunk cache's
//! tick:
//! - every chunk within 8 of a player is a candidate, gathered in a `HashSet<ChunkPos>` and visited in its order;
//! - for each category (monsters, animals, squid) whose count in the level is under its cap times the candidates over
//!   256, each candidate chunk picks a mob from its biome's list by weight, and a random block in it;
//! - from that block, three packs of four tries walk up to five blocks each way; each try that finds a free place,
//!   no player within 24 blocks and the world spawn at least 24 blocks away makes the mob, turns it at random, and
//!   keeps it if it may spawn there (`canSpawn`), until the pack is as big as the mob allows;
//! - a spider is ridden by a skeleton one time in a hundred, and a sheep takes a random colour.
//!
//! [`spawn_near_sleepers`] is what the level calls when every player has slept long enough, if `spawnEnemies` and
//! the difficulty is 1 or more, before it would make the morning (`Level.tick`'s `MobSpawner.spawnNearSleepers`):
//! for each player, up to twenty tries at a spider, zombie or skeleton within 32 blocks that has a path to it. The
//! first that has one appears beside the bed and wakes the player, and there is no morning.
//!
//! b1.7.3 had nothing more: population spawns no animals (no `postProcessSpawnMobs`), and there are no per-player
//! caps (decision D4 keeps b1.7.3's).
//!
//! # Kept quirks
//!
//! - The number returned counts each mob several times: `count += clusterSize` runs after every try that got as far
//!   as making a mob, with the pack's size so far. Nothing in b1.7.3 reads it.
//! - Once a pack is as big as the mob allows, the spawner moves on to the next chunk (`continue label130`), so one
//!   chunk makes at most one full pack per category and tick.
//! - `y` moves by `nextInt(1) - nextInt(1)`, always 0, which still draws two numbers.
//!
//! # Where Java read chunks that were not loaded
//!
//! The spawner reads blocks round each player as far as 8 chunks and up to 20 blocks more for a pack's walk.
//! b1.7.3's singleplayer `ChunkCache` loaded or made a chunk the first time anything read it; this level reads a
//! chunk that is not loaded as air, and adds no mob there. The server keeps the chunks round its players loaded
//! (WP11), which covers the spawner's reach at any view distance of 10 or more.

use super::Level;
use super::java_hash_set::JavaHashSet;
use crate::block::bed::BedBlock;
use crate::entity::animal::Sheep;
use crate::entity::animal::sheep::get_sheep_color;
use crate::entity::entity::entity_ride;
use crate::entity::mob::mob_play_ambient_sound;
use crate::entity::monster::{Skeleton, Spider, Zombie};
use crate::entity::player::player::player_stop_sleep_in_bed;
use crate::entity::{Entity, EntityKind, MobCategory, entity_io};
use crate::level::LevelSource;
use crate::material;
use crate::pathfinder::{PathEntity, PathRegion, find_path};
use pc_core::pos::{BlockPos, ChunkPos};
use pc_core::{EntityId, mth};

/// `bedEnemies`: what may wake a sleeping player, in Java's order.
const BED_ENEMIES: [EntityKind; 3] = [EntityKind::Spider, EntityKind::Zombie, EntityKind::Skeleton];

/// The spawner's state: Java's static `chunksToPoll`.
///
/// Java kept the set in a static field, so every level shared it, and `clear()` keeps a `HashSet`'s table: once two
/// players far apart have grown it to 1,024 buckets, one player's 289 chunks are visited in a 1,024-bucket order ever
/// after. So the server keeps one `MobSpawner` for all its levels, as long as it runs.
#[derive(Default)]
pub struct MobSpawner {
    chunks_to_poll: JavaHashSet<ChunkPos>,
}

impl MobSpawner {
    pub fn new() -> Self {
        Self::default()
    }

    /// `tick(level, spawnEnemies, spawnFriendlies)`: one tick of natural spawning in `level`. Returns Java's count
    /// (see the module docs' quirks).
    pub fn tick(&mut self, level: &mut Level, spawn_enemies: bool, spawn_friendlies: bool) -> i32 {
        if !spawn_enemies && !spawn_friendlies {
            return 0;
        }
        self.chunks_to_poll.clear();
        for i in 0..level.players.len() {
            let Some(p) = level.entities.get(level.players[i]) else { continue };
            let xx = mth::floor_f64(p.base().x / 16.0);
            let zz = mth::floor_f64(p.base().z / 16.0);
            let r = 8;
            for j in -r..=r {
                for k in -r..=r {
                    self.chunks_to_poll.insert(ChunkPos::new(j + xx, k + zz));
                }
            }
        }

        let mut count = 0;
        let spawn_pos = level.get_shared_spawn_pos();
        let polled = self.chunks_to_poll.len() as i32;
        for category in MobCategory::VALUES {
            if (!category.is_friendly() || spawn_friendlies)
                && (category.is_friendly() || spawn_enemies)
                && level.count_instance_of(category.get_base_class()) as i32
                    <= category.get_max_instances_per_chunk() * polled / 256
            {
                'chunks: for cp in self.chunks_to_poll.iter() {
                    let biome = level.get_biome_source().get_biome(cp.x << 4, cp.z << 4);
                    let mobs = biome.get_mobs(category);
                    if mobs.is_empty() {
                        continue;
                    }
                    let total: i32 = mobs.iter().map(|m| m.random_weight).sum();
                    let mut num_mobs = level.random.next_int_bounded(total);
                    let mut mob_data = &mobs[0];
                    for m in mobs {
                        num_mobs -= m.random_weight;
                        if num_mobs < 0 {
                            mob_data = m;
                            break;
                        }
                    }

                    let start = get_random_pos_within(level, cp.x * 16, cp.z * 16);
                    let (x_start, y_start, z_start) = (start.x, start.y, start.z);
                    if level.is_solid_tile(x_start, y_start, z_start)
                        || level.get_material(x_start, y_start, z_start) != category.get_spawn_position_material()
                    {
                        continue;
                    }
                    let mut cluster_size = 0;
                    for _dd in 0..3 {
                        let mut x = x_start;
                        let mut y = y_start;
                        let mut z = z_start;
                        let ss = 6;
                        for _ll in 0..4 {
                            x += level.random.next_int_bounded(ss) - level.random.next_int_bounded(ss);
                            y += level.random.next_int_bounded(1) - level.random.next_int_bounded(1);
                            z += level.random.next_int_bounded(ss) - level.random.next_int_bounded(ss);
                            if !is_spawn_position_ok(category, level, x, y, z) {
                                continue;
                            }
                            let xx = x as f32 + 0.5;
                            let yy = y as f32;
                            let zz = z as f32 + 0.5;
                            if level.get_nearest_player_xyz(xx as f64, yy as f64, zz as f64, 24.0).is_some() {
                                continue;
                            }
                            let xd = xx - spawn_pos.x as f32;
                            let yd = yy - spawn_pos.y as f32;
                            let zd = zz - spawn_pos.z as f32;
                            let sd = xd * xd + yd * yd + zd * zd;
                            if sd < 576.0 {
                                continue;
                            }
                            // Java made the mob by reflection, and gave up the whole tick if that threw.
                            let Some(mut tmp) = entity_io::new_entity(mob_data.entity_id, level) else {
                                return count;
                            };
                            let y_rot = level.random.next_float() * 360.0;
                            tmp.base_mut().move_to(xx as f64, yy as f64, zz as f64, y_rot, 0.0);
                            let Some(mob) = tmp.as_mob_mut() else { return count };
                            if mob.can_spawn(level) {
                                cluster_size += 1;
                                let max_cluster = mob.get_max_spawn_cluster_size();
                                let (id, kind) = (tmp.base().id, tmp.kind());
                                level.add_entity(tmp);
                                finalize_mob_settings(level, id, kind, y_rot, xx, yy, zz);
                                if cluster_size >= max_cluster {
                                    continue 'chunks;
                                }
                            }
                            count += cluster_size;
                        }
                    }
                }
            }
        }
        count
    }
}

/// `getRandomPosWithin(level, xo, zo)`: a random block in the chunk column at `(xo, zo)`.
fn get_random_pos_within(level: &mut Level, xo: i32, zo: i32) -> BlockPos {
    let x = xo + level.random.next_int_bounded(16);
    let y = level.random.next_int_bounded(128);
    let z = zo + level.random.next_int_bounded(16);
    BlockPos::new(x, y, z)
}

/// `isSpawnPositionOk(category, level, x, y, z)`: for squid, liquid with no solid block above; for the rest, a solid
/// block below, and room for two blocks that are neither solid nor liquid (only the lower one is checked for liquid).
pub fn is_spawn_position_ok(category: MobCategory, level: &Level, x: i32, y: i32, z: i32) -> bool {
    if *category.get_spawn_position_material() == material::WATER {
        level.get_material(x, y, z).is_liquid() && !level.is_solid_tile(x, y + 1, z)
    } else {
        level.is_solid_tile(x, y - 1, z)
            && !level.is_solid_tile(x, y, z)
            && !level.get_material(x, y, z).is_liquid()
            && !level.is_solid_tile(x, y + 1, z)
    }
}

/// `finalizeMobSettings(mob, level, xx, yy, zz)`, for the mob `id` just added: a spider gets a skeleton rider one
/// time in a hundred, and a sheep a random colour. `kind` and `y_rot` are the mob's: Java read them from the mob even
/// where the level had not taken it (its chunk not loaded), and the draws happen all the same.
fn finalize_mob_settings(level: &mut Level, id: EntityId, kind: EntityKind, y_rot: f32, xx: f32, yy: f32, zz: f32) {
    if kind == EntityKind::Spider && level.random.next_int_bounded(100) == 0 {
        let mut e = Skeleton::new(level);
        e.move_to(xx as f64, yy as f64, zz as f64, y_rot, 0.0);
        let skeleton = e.id;
        level.add_entity(Box::new(e));
        level.with_entity(skeleton, |e, level| {
            level.with_entity(id, |mob, level| entity_ride(level, e, Some(mob)));
        });
    } else if kind == EntityKind::Sheep {
        let color = get_sheep_color(&mut level.random);
        if let Some(sheep) = level.entities.get_mut(id).and_then(|e| e.downcast_mut::<Sheep>()) {
            sheep.set_color(color);
        }
    }
}

/// `spawnNearSleepers(level, level.players)`: tries to wake each player with a monster that can walk to it (see the
/// module docs). Whether any did; if none did, the level makes the morning. Java's only caller passed the level's
/// own player list, which nothing here changes.
pub fn spawn_near_sleepers(level: &mut Level) -> bool {
    let mut result = false;
    for p in 0..level.players.len() {
        let pid = level.players[p];
        let enemies = BED_ENEMIES;
        let mut spawned = false;
        let mut i = 0;
        while i < 20 && !spawned {
            let Some(player) = level.entities.get(pid) else { break };
            let (px, py, pz, p_y0) = (player.base().x, player.base().y, player.base().z, player.base().bb.y0);
            let x = mth::floor_f64(px) + level.random.next_int_bounded(32) - level.random.next_int_bounded(32);
            let z = mth::floor_f64(pz) + level.random.next_int_bounded(32) - level.random.next_int_bounded(32);
            let mut y0 = mth::floor_f64(py) + level.random.next_int_bounded(16) - level.random.next_int_bounded(16);
            if y0 < 1 {
                y0 = 1;
            } else if y0 > 128 {
                y0 = 128;
            }
            let type_ = level.random.next_int_bounded(enemies.len() as i32) as usize;
            let mut y = y0;
            while y > 2 && !level.is_solid_tile(x, y - 1, z) {
                y -= 1;
            }
            while !is_spawn_position_ok(MobCategory::Monster, level, x, y, z) && y < y0 + 16 && y < 128 {
                y += 1;
            }
            if y < y0 + 16 && y < 128 {
                let xx = x as f32 + 0.5;
                let yy = y as f32;
                let zz = z as f32 + 0.5;
                let mut mob: Box<dyn Entity> = match enemies[type_] {
                    EntityKind::Spider => Box::new(Spider::new(level)),
                    EntityKind::Zombie => Box::new(Zombie::new(level)),
                    _ => Box::new(Skeleton::new(level)),
                };
                let y_rot = level.random.next_float() * 360.0;
                mob.base_mut().move_to(xx as f64, yy as f64, zz as f64, y_rot, 0.0);
                if mob.as_mob_mut().expect("a monster").can_spawn(level) {
                    // Java's `new PathFinder(level)` read the level itself, not a region round the mob.
                    let region = PathRegion::new(level, -32_000_000, -32_000_000, 32_000_000, 32_000_000);
                    let b = mob.base();
                    let from = PathEntity { bb: b.bb, bb_width: b.bb_width, bb_height: b.bb_height };
                    let path = find_path(&region, &from, px, p_y0, pz, 32.0);
                    if let Some(path) = path
                        && path.length > 1
                        && let Some((fx, fy, fz)) = path.last()
                        && (fx as f64 - px).abs() < 1.5
                        && (fz as f64 - pz).abs() < 1.5
                        && (fy as f64 - py).abs() < 1.5
                    {
                        let pos = BedBlock::find_stand_up_position(
                            level,
                            mth::floor_f64(px),
                            mth::floor_f64(py),
                            mth::floor_f64(pz),
                            1,
                        )
                        .unwrap_or(BlockPos::new(x, y + 1, z));
                        let (sx, sy, sz) = (pos.x as f32 + 0.5, pos.y as f32, pos.z as f32 + 0.5);
                        mob.base_mut().move_to(sx as f64, sy as f64, sz as f64, 0.0, 0.0);
                        let (id, kind) = (mob.base().id, mob.kind());
                        level.add_entity(mob);
                        finalize_mob_settings(level, id, kind, 0.0, sx, sy, sz);
                        // `ServerPlayer.stopSleepInBed` told the players round it and moved its client: the
                        // server's player sees itself wake at the end of its tick and does both then.
                        level.with_entity(pid, |p, level| {
                            if let Some(p) = p.as_player_mut() {
                                player_stop_sleep_in_bed(p, level, true, false, false);
                            }
                        });
                        level.with_entity(id, |m, level| {
                            if let Some(m) = m.as_mob_mut() {
                                mob_play_ambient_sound(m, level);
                            }
                        });
                        result = true;
                        spawned = true;
                    }
                }
            }
            i += 1;
        }
    }
    result
}
