//! `world.entity.PathfinderMob`: a mob that walks paths, toward an attack target or to a spot it likes.

use super::animal::animal;
use super::entity::entity_is_in_lava;
use super::mob::{self, Mob, MobBase, mob_can_see_id, mob_look_at};
use super::monster::monster;
use crate::level::Level;
use crate::pathfinder::Path;
use pc_core::java::atan2;
use pc_core::{EntityId, mth};
use std::f32::consts::PI;
use std::ops::{Deref, DerefMut};

/// `PathfinderMob`'s fields.
#[derive(Clone, Debug)]
pub struct PathfinderMobBase {
    pub mob: MobBase,
    pub path: Option<Path>,
    pub attack_target: Option<EntityId>,
    pub hold_ground: bool,
}

impl PathfinderMobBase {
    pub fn new(mob: MobBase) -> Self {
        PathfinderMobBase { mob, path: None, attack_target: None, hold_ground: false }
    }

    /// `isPathFinding`.
    pub fn is_path_finding(&self) -> bool {
        self.path.is_some()
    }
}

impl Deref for PathfinderMobBase {
    type Target = MobBase;

    fn deref(&self) -> &MobBase {
        &self.mob
    }
}

impl DerefMut for PathfinderMobBase {
    fn deref_mut(&mut self) -> &mut MobBase {
        &mut self.mob
    }
}

/// What `PathfinderMob`'s subclasses override.
pub trait PathfinderMob: Mob {
    fn pathfinder(&self) -> &PathfinderMobBase;

    fn pathfinder_mut(&mut self) -> &mut PathfinderMobBase;

    /// `shouldHoldGround`: it faces its target while walking, rather than turning to the path.
    fn should_hold_ground(&self) -> bool {
        false
    }

    /// `checkHurtTarget(target, distance)`: it sees its target `distance` away.
    fn check_hurt_target(&mut self, level: &mut Level, target: EntityId, distance: f32) {
        if self.kind().is_monster() {
            monster::monster_check_hurt_target(
                self.as_pathfinder_mob_mut().expect("a pathfinder mob"),
                level,
                target,
                distance,
            );
        }
    }

    /// `checkCantSeeTarget(target, distance)`.
    fn check_cant_see_target(&mut self, level: &mut Level, target: EntityId, distance: f32) {
        let _ = (level, target, distance);
    }

    /// `getWalkTargetValue(x, y, z)`: how much it likes to walk to the block.
    fn get_walk_target_value(&self, level: &Level, x: i32, y: i32, z: i32) -> f32 {
        let kind = self.kind();
        if kind.is_monster() {
            monster::monster_get_walk_target_value(level, x, y, z)
        } else if kind.is_animal() {
            animal::animal_get_walk_target_value(level, x, y, z)
        } else {
            0.0
        }
    }

    /// `findAttackTarget`.
    fn find_attack_target(&mut self, level: &mut Level) -> Option<EntityId> {
        if self.kind().is_monster() {
            monster::monster_find_attack_target(self.as_pathfinder_mob_mut().expect("a pathfinder mob"), level)
        } else {
            None
        }
    }
}

/// `level.findPath(this, target, maxDist)`, for the entity at hand.
fn find_path_to(p: &dyn PathfinderMob, level: &Level, target: EntityId, max_dist: f32) -> Option<Path> {
    level.find_path_to_entity(p.base(), target, max_dist)
}

/// `PathfinderMob.updateAi`: picks and chases a target, strolls about, and follows its path.
pub fn pathfinder_mob_update_ai(p: &mut dyn PathfinderMob, level: &mut Level) {
    p.pathfinder_mut().hold_ground = p.should_hold_ground();
    let max_dist = 16.0f32;
    match p.pathfinder().attack_target {
        None => {
            let target = p.find_attack_target(level);
            p.pathfinder_mut().attack_target = target;
            if let Some(target) = target {
                let path = find_path_to(p, level, target, max_dist);
                p.pathfinder_mut().path = path;
            }
        }
        Some(target) if !level.entities.get(target).is_some_and(|t| t.is_alive()) => {
            p.pathfinder_mut().attack_target = None;
        }
        Some(target) => {
            let t = level.entities.get(target).expect("checked above");
            let d = t.base().distance_to(p.base());
            if mob_can_see_id(p, level, target) {
                p.check_hurt_target(level, target, d);
            } else {
                p.check_cant_see_target(level, target, d);
            }
        }
    }

    let pm = p.pathfinder_mut();
    let hold_ground = pm.hold_ground;
    let wander = hold_ground || pm.attack_target.is_none() || pm.path.is_some() && pm.random.next_int_bounded(20) != 0;
    if wander {
        if !hold_ground && {
            let pm = p.pathfinder_mut();
            pm.path.is_none() && pm.random.next_int_bounded(80) == 0 || pm.random.next_int_bounded(80) == 0
        } {
            pathfinder_mob_find_random_stroll_location(p, level);
        }
    } else {
        let target = p.pathfinder().attack_target.expect("not wandering");
        let path = find_path_to(p, level, target, max_dist);
        p.pathfinder_mut().path = path;
    }

    let y_floor = mth::floor_f64(p.base().bb.y0 + 0.5);
    let in_water = p.is_was_in_water(level);
    let in_lava = entity_is_in_lava(p.base(), level);
    p.base_mut().x_rot = 0.0;
    let follow = p.pathfinder().path.is_some() && p.base_mut().random.next_int_bounded(100) != 0;
    if follow {
        let pm = p.pathfinder_mut();
        let bb_width = pm.bb_width;
        let mut target = pm.path.as_ref().map(|path| path.current(bb_width));
        let r = (pm.bb_width * 2.0) as f64;
        while let Some(t) = target {
            if t.distance_to_sqr_xyz(pm.x, t.y, pm.z) >= r * r {
                break;
            }
            let path = pm.path.as_mut().expect("following a path");
            path.next();
            if path.is_done() {
                target = None;
                pm.path = None;
            } else {
                target = Some(path.current(bb_width));
            }
        }
        pm.jumping = false;
        if let Some(t) = target {
            let xd = t.x - pm.x;
            let zd = t.z - pm.z;
            let yd = t.y - y_floor as f64;
            let y_rot_d = (atan2(zd, xd) * 180.0 / PI as f64) as f32 - 90.0;
            let mut rot_diff = y_rot_d - pm.y_rot;
            pm.yya = pm.run_speed;
            while rot_diff < -180.0 {
                rot_diff += 360.0;
            }
            while rot_diff >= 180.0 {
                rot_diff -= 360.0;
            }
            if rot_diff > 30.0 {
                rot_diff = 30.0;
            }
            if rot_diff < -30.0 {
                rot_diff = -30.0;
            }
            pm.mob.entity.y_rot += rot_diff;
            if pm.hold_ground {
                if let Some(attacker) = pm.attack_target.and_then(|id| level.entities.get(id)) {
                    let xd2 = attacker.base().x - pm.x;
                    let zd2 = attacker.base().z - pm.z;
                    let oldy_rot = pm.y_rot;
                    pm.mob.entity.y_rot = (atan2(zd2, xd2) * 180.0 / PI as f64) as f32 - 90.0;
                    rot_diff = (oldy_rot - pm.y_rot + 90.0) * PI / 180.0;
                    pm.xxa = -mth::sin(rot_diff) * pm.yya * 1.0;
                    pm.yya = mth::cos(rot_diff) * pm.yya * 1.0;
                }
            }
            if yd > 0.0 {
                pm.jumping = true;
            }
        }
        if let Some(target) = p.pathfinder().attack_target {
            mob_look_at(p, level, target, 30.0, 30.0);
        }
        let pm = p.pathfinder_mut();
        if pm.horizontal_collision && !pm.is_path_finding() {
            pm.jumping = true;
        }
        if pm.random.next_float() < 0.8 && (in_water || in_lava) {
            pm.jumping = true;
        }
    } else {
        mob::mob_update_ai(p, level);
        p.pathfinder_mut().path = None;
    }
}

/// `findRandomStrollLocation`: the best of ten blocks near it, by `getWalkTargetValue`, and a path there.
pub fn pathfinder_mob_find_random_stroll_location(p: &mut dyn PathfinderMob, level: &mut Level) {
    let mut has_best = false;
    let mut x_best = -1;
    let mut y_best = -1;
    let mut z_best = -1;
    let mut best = -99999.0f32;
    for _ in 0..10 {
        let b = p.base_mut();
        let xt = mth::floor_f64(b.x + b.random.next_int_bounded(13) as f64 - 6.0);
        let yt = mth::floor_f64(b.y + b.random.next_int_bounded(7) as f64 - 3.0);
        let zt = mth::floor_f64(b.z + b.random.next_int_bounded(13) as f64 - 6.0);
        let value = p.get_walk_target_value(level, xt, yt, zt);
        if value > best {
            best = value;
            x_best = xt;
            y_best = yt;
            z_best = zt;
            has_best = true;
        }
    }
    if has_best {
        let path = level.find_path_to_block(p.base(), x_best, y_best, z_best, 10.0);
        p.pathfinder_mut().path = path;
    }
}

/// `PathfinderMob.canSpawn`: as a mob, and on a block it would walk to.
pub fn pathfinder_mob_can_spawn(p: &mut dyn PathfinderMob, level: &mut Level) -> bool {
    let b = p.base();
    let xt = mth::floor_f64(b.x);
    let yt = mth::floor_f64(b.bb.y0);
    let zt = mth::floor_f64(b.z);
    mob::mob_can_spawn(p, level) && p.get_walk_target_value(level, xt, yt, zt) >= 0.0
}

/// Implements [`Mob::mob`], [`Mob::mob_mut`], [`PathfinderMob::pathfinder`] and [`PathfinderMob::pathfinder_mut`]
/// for a struct that derefs to [`PathfinderMobBase`].
#[macro_export]
macro_rules! pathfinder_mob_common {
    () => {
        fn pathfinder(&self) -> &$crate::entity::PathfinderMobBase {
            self
        }

        fn pathfinder_mut(&mut self) -> &mut $crate::entity::PathfinderMobBase {
            self
        }
    };
}

/// Implements [`Mob::mob`] and [`Mob::mob_mut`] for a struct that derefs to [`MobBase`].
#[macro_export]
macro_rules! mob_common {
    () => {
        fn mob(&self) -> &$crate::entity::MobBase {
            self
        }

        fn mob_mut(&mut self) -> &mut $crate::entity::MobBase {
            self
        }
    };
}
