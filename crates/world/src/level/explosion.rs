//! An explosion: the rays that pick the blocks it blows, the entities it hurts and pushes, the fire it sets, and
//! then the bang, the smoke and the blocks gone with their drops (Java: `net.minecraft.world.level.Explosion`, with
//! `Level.explode` and `Level.getSeenPercent`).
//!
//! Java ran it in two halves, and so does this:
//! - [`Explosion::explode`] casts 1,352 rays from the centre, one through each cell on the surface of a 16 × 16 × 16
//!   cube. Each ray starts with `r × (0.7 + 0.6 × random)` of power and steps 0.3 blocks at a time, losing
//!   `0.225` a step and `(resistance / 5 + 0.3) × 0.3` in each block it passes; every block it reaches with power
//!   left is blown. Then every entity within `2r` is hurt and pushed by how near it is and how much of it the centre
//!   sees. With `fire`, each blown place that is empty, over a solid block, catches fire one time in three.
//! - [`Explosion::add_particles`] plays the bang, and for each blown block, last to first, makes its smoke (if asked)
//!   and removes it, dropping what it holds three times in ten.
//!
//! The blown blocks are a `HashSet<TilePos>` in Java, and both halves walk it in its order, so it is a
//! [`JavaHashSet`] here: the order decides which drop comes from which draw of the level's random.
//!
//! # Kept quirk: no fire is left
//!
//! The fire goes only in blown places, and the second half then clears every blown place that is not empty, the new
//! fire too. So b1.7.3's blasts with fire (ghast fireballs) leave none; the fire is set and cleared at once, with the
//! block updates both make.
//!
//! # Where it runs
//!
//! - [`Level::explode`] runs both halves on the level that exploded, as Java's `Level.explode` did in singleplayer.
//!   `level.explosion_particles` is what it passes to `add_particles`: true as b1.7.3's `Level` (the integrated
//!   server, so that the level's random draws what singleplayer drew), false on a dedicated server's level, as
//!   `ServerLevel.explode` passed. The listeners then hear [`LevelListener::explode`](super::LevelListener::explode)
//!   with the blown blocks in Java's order: the server sends the `Explode` packet from there.
//! - [`handle_explosion`] is the client's half (`ClientConnection.handleExplosion`): the packet's blocks and the
//!   second half on the client's level.

use super::Level;
use super::entities::with_entity_query;
use super::java_hash_set::JavaHashSet;
use crate::block::blocks;
use crate::entity::{Entity, Source};
use crate::ids::block as tile;
use pc_core::pos::BlockPos;
use pc_core::{Aabb, EntityId, JavaRandom, Vec3, mth, randoms};

/// The salt of an explosion's random in exact runs (`Randoms.next(0x45L)`).
const RANDOM_KIND: i64 = 0x45;

/// See the module docs.
pub struct Explosion {
    /// `fire`: whether it sets fire to the places it empties.
    pub fire: bool,
    /// Its own random, which only the fire draws from. Clock-seeded, or in exact runs the next of
    /// `Randoms.next(0x45)`'s sequence.
    random: JavaRandom,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// `source`: the entity that exploded (a creeper), which it neither hurts nor pushes.
    pub source: Option<EntityId>,
    pub r: f32,
    /// `toBlow`: the blocks it blows, in Java's `HashSet` order.
    pub to_blow: JavaHashSet<BlockPos>,
}

impl Explosion {
    /// `new Explosion(level, source, x, y, z, r)`.
    pub fn new(source: Option<EntityId>, x: f64, y: f64, z: f64, r: f32) -> Self {
        Explosion { fire: false, random: randoms::next(RANDOM_KIND), x, y, z, source, r, to_blow: JavaHashSet::new() }
    }

    /// The blown blocks in Java's order: what `ExplodePacket` carries, and what both halves walk.
    pub fn blocks(&self) -> Vec<BlockPos> {
        self.to_blow.iter().collect()
    }

    /// `explode()`: picks the blocks, hurts and pushes the entities, and sets the fire. `source` is the entity that
    /// exploded, acting right now and so out of the level's arena; it is who the damage comes from.
    pub fn explode(&mut self, level: &mut Level, mut source: Option<&mut dyn Entity>) {
        let org = self.r;
        let size = 16;
        for xx in 0..size {
            for yy in 0..size {
                for zz in 0..size {
                    if xx == 0 || xx == size - 1 || yy == 0 || yy == size - 1 || zz == 0 || zz == size - 1 {
                        // Float arithmetic in Java, widened at the end.
                        let mut xd = (xx as f32 / (size as f32 - 1.0) * 2.0 - 1.0) as f64;
                        let mut yd = (yy as f32 / (size as f32 - 1.0) * 2.0 - 1.0) as f64;
                        let mut zd = (zz as f32 / (size as f32 - 1.0) * 2.0 - 1.0) as f64;
                        let d = (xd * xd + yd * yd + zd * zd).sqrt();
                        xd /= d;
                        yd /= d;
                        zd /= d;
                        let mut remaining_power = self.r * (0.7 + level.random.next_float() * 0.6);
                        let mut xp = self.x;
                        let mut yp = self.y;
                        let mut zp = self.z;
                        let step_size = 0.3f32;
                        while remaining_power > 0.0 {
                            let xt = mth::floor_f64(xp);
                            let yt = mth::floor_f64(yp);
                            let zt = mth::floor_f64(zp);
                            let t = level.get_tile(xt, yt, zt);
                            if t > 0 {
                                let resistance = blocks().block(t).get_explosion_resistance(source.as_deref());
                                remaining_power -= (resistance + 0.3) * step_size;
                            }
                            if remaining_power > 0.0 {
                                self.to_blow.insert(BlockPos::new(xt, yt, zt));
                            }
                            xp += xd * step_size as f64;
                            yp += yd * step_size as f64;
                            zp += zd * step_size as f64;
                            remaining_power -= step_size * 0.75;
                        }
                    }
                }
            }
        }

        self.r *= 2.0;
        let r = self.r as f64;
        let x0 = mth::floor_f64(self.x - r - 1.0);
        let x1 = mth::floor_f64(self.x + r + 1.0);
        let y0 = mth::floor_f64(self.y - r - 1.0);
        let y1 = mth::floor_f64(self.y + r + 1.0);
        let z0 = mth::floor_f64(self.z - r - 1.0);
        let z1 = mth::floor_f64(self.z + r + 1.0);
        let bb = Aabb::new(x0 as f64, y0 as f64, z0 as f64, x1 as f64, y1 as f64, z1 as f64);
        let center = Vec3::new(self.x, self.y, self.z);
        let (x, y, z) = (self.x, self.y, self.z);
        with_entity_query(|entities| {
            level.get_entities_into(self.source, &bb, entities);
            for &id in entities.iter() {
                let Some(e) = level.entities.get(id) else { continue };
                let b = e.base();
                let dist = b.distance_to_xyz(x, y, z) / r;
                if dist <= 1.0 {
                    let mut xa = b.x - x;
                    let mut ya = b.y - y;
                    let mut za = b.z - z;
                    let ida = mth::sqrt_f64(xa * xa + ya * ya + za * za) as f64;
                    xa /= ida;
                    ya /= ida;
                    za /= ida;
                    let e_bb = b.bb;
                    let sp = level.get_seen_percent(center, &e_bb) as f64;
                    let pow = (1.0 - dist) * sp;
                    let damage = ((pow * pow + pow) / 2.0 * 8.0 * r + 1.0) as i32;
                    level.with_entity(id, |e, level| {
                        let from = match source.as_deref_mut() {
                            Some(s) => Source::Entity(s),
                            None => Source::None,
                        };
                        e.hurt(level, from, damage);
                        let push = pow;
                        let b = e.base_mut();
                        b.xd += xa * push;
                        b.yd += ya * push;
                        b.zd += za * push;
                    });
                }
            }
        });

        self.r = org;
        if self.fire {
            let to_blow = self.blocks();
            for tp in to_blow.iter().rev() {
                let (xt, yt, zt) = (tp.x, tp.y, tp.z);
                let t = level.get_tile(xt, yt, zt);
                let b = level.get_tile(xt, yt - 1, zt);
                if t == 0 && blocks().solid[b as usize] && self.random.next_int_bounded(3) == 0 {
                    level.set_tile(xt, yt, zt, tile::FIRE);
                }
            }
        }
    }

    /// `addParticles(particles)` (what later versions call `finalizeExplosion`): the bang, then each blown block
    /// from last to first: its smoke if `particles`, and the block gone with its drops.
    pub fn add_particles(&self, level: &mut Level, particles: bool) {
        add_particles(level, self.x, self.y, self.z, self.r, &self.blocks(), particles);
    }
}

/// `addParticles` on blocks in a given order.
fn add_particles(level: &mut Level, x: f64, y: f64, z: f64, r: f32, to_blow: &[BlockPos], particles: bool) {
    let pitch = (1.0 + (level.random.next_float() - level.random.next_float()) * 0.2) * 0.7;
    level.play_sound(x, y, z, "random.explode", 4.0, pitch);
    for tp in to_blow.iter().rev() {
        let (xt, yt, zt) = (tp.x, tp.y, tp.z);
        let t = level.get_tile(xt, yt, zt);
        if particles {
            // `xt + nextFloat()` adds an int and a float: float arithmetic in Java.
            let xa = (xt as f32 + level.random.next_float()) as f64;
            let ya = (yt as f32 + level.random.next_float()) as f64;
            let za = (zt as f32 + level.random.next_float()) as f64;
            let mut xd = xa - x;
            let mut yd = ya - y;
            let mut zd = za - z;
            let invdd = mth::sqrt_f64(xd * xd + yd * yd + zd * zd) as f64;
            xd /= invdd;
            yd /= invdd;
            zd /= invdd;
            let mut speed = 0.5 / (invdd / r as f64 + 0.1);
            speed *= (level.random.next_float() * level.random.next_float() + 0.3) as f64;
            xd *= speed;
            yd *= speed;
            zd *= speed;
            level.add_particle("explode", (xa + x * 1.0) / 2.0, (ya + y * 1.0) / 2.0, (za + z * 1.0) / 2.0, xd, yd, zd);
            level.add_particle("smoke", xa, ya, za, xd, yd, zd);
        }
        if t > 0
            && let Some(block) = blocks().get(t)
        {
            let data = level.get_data(xt, yt, zt);
            block.spawn_resources_odds(level, xt, yt, zt, data, 0.3);
            level.set_tile(xt, yt, zt, 0);
            block.was_exploded(level, xt, yt, zt);
        }
    }
}

/// `ClientConnection.handleExplosion(packet)`: the client's half of an explosion the server reports. b1.7.3 made an
/// `Explosion` with the packet's blocks and ran `addParticles(true)` on the client's level: the bang, the smoke, and
/// each block removed (to come back unless the server confirms it). The packet's reader put the blocks into a new
/// `HashSet`, so they are walked in that set's order, not the order they came in.
///
/// No explosion random is made here: Java's client made one it never drew from, and in exact runs that would take a
/// number from the sequence the server's explosions are seeded from, which a singleplayer game never did.
pub fn handle_explosion(level: &mut Level, x: f64, y: f64, z: f64, r: f32, to_blow: &[BlockPos]) {
    let mut set = JavaHashSet::new();
    for &tp in to_blow {
        set.insert(tp);
    }
    let to_blow: Vec<BlockPos> = set.iter().collect();
    add_particles(level, x, y, z, r, &to_blow, true);
}

impl Level {
    /// `explode(source, x, y, z, r, fire)`: an explosion here, run whole: see the module docs. `source` is the entity
    /// that exploded (a creeper), acting and so out of the arena; none for TNT, fireballs and beds.
    pub fn explode(
        &mut self,
        source: Option<&mut dyn Entity>,
        x: f64,
        y: f64,
        z: f64,
        r: f32,
        fire: bool,
    ) -> Explosion {
        let source_id = source.as_ref().map(|s| s.base().id);
        let mut explosion = Explosion::new(source_id, x, y, z, r);
        explosion.fire = fire;
        explosion.explode(self, source);
        let particles = self.explosion_particles;
        explosion.add_particles(self, particles);
        // WP11: the server's listener sends `ExplodePacket(x, y, z, r, toBlow)` to the players within 64 blocks in
        // this dimension (`ServerLevel.explode`'s `sendToAllNear`), and a dedicated server's level sets
        // `explosion_particles` to false.
        if !self.listeners_mut().is_empty() {
            let to_blow = explosion.blocks();
            for l in self.listeners_mut() {
                l.explode(x, y, z, r, &to_blow);
            }
        }
        explosion
    }

    /// `getSeenPercent(center, bb)`: the share of points on a grid through the box (about two to a block each way)
    /// from which the centre can be seen with no block in between.
    pub fn get_seen_percent(&self, center: Vec3, bb: &Aabb) -> f32 {
        let xs = 1.0 / ((bb.x1 - bb.x0) * 2.0 + 1.0);
        let ys = 1.0 / ((bb.y1 - bb.y0) * 2.0 + 1.0);
        let zs = 1.0 / ((bb.z1 - bb.z0) * 2.0 + 1.0);
        let mut hits = 0;
        let mut count = 0;
        // The steps are floats summed in doubles and rounded back, as Java's `xx = (float)(xx + xs)`.
        let mut xx = 0.0f32;
        while xx <= 1.0 {
            let mut yy = 0.0f32;
            while yy <= 1.0 {
                let mut zz = 0.0f32;
                while zz <= 1.0 {
                    let x = bb.x0 + (bb.x1 - bb.x0) * xx as f64;
                    let y = bb.y0 + (bb.y1 - bb.y0) * yy as f64;
                    let z = bb.z0 + (bb.z1 - bb.z0) * zz as f64;
                    if self.clip(Vec3::new(x, y, z), center, false, false).is_none() {
                        hits += 1;
                    }
                    count += 1;
                    zz = (zz as f64 + zs) as f32;
                }
                yy = (yy as f64 + ys) as f32;
            }
            xx = (xx as f64 + xs) as f32;
        }
        hits as f32 / count as f32
    }
}
