//! `world.entity.monster.Ghast`: floats about the Nether and shoots fireballs at a player it sees within 64 blocks.
//! Data 16 is 1 while it is about to fire (its texture changes).

use crate::entity::entity::{is_removed, play_sound, with_cubes};
use crate::entity::flying_mob;
use crate::entity::mob::{self, MobBase, mob_can_see_id, mob_get_view_vector};
use crate::entity::projectile::fireball::Fireball;
use crate::entity::{Entity, EntityBase, EntityKind, Mob};
use crate::ids::item;
use crate::level::Level;
use pc_core::java::atan2;
use pc_core::{EntityId, mth};
use std::f32::consts::PI;

/// See the module docs.
#[derive(Clone, Debug)]
pub struct Ghast {
    pub mob: MobBase,
    pub float_duration: i32,
    pub x_target: f64,
    pub y_target: f64,
    pub z_target: f64,
    pub target: Option<EntityId>,
    pub retarget_time: i32,
    pub o_charge: i32,
    pub charge: i32,
}

crate::entity_deref!(Ghast, mob, MobBase);

impl Ghast {
    /// `new Ghast(level)`.
    pub fn new(level: &Level) -> Self {
        let mut entity = EntityBase::new(level.next_entity_id());
        entity.entity_data.define_byte(16, 0);
        let mut mob = MobBase::new(entity);
        mob.texture_name = "/mob/ghast.png";
        mob.entity.set_size(4.0, 4.0);
        mob.entity.fire_immune = true;
        Ghast {
            mob,
            float_duration: 0,
            x_target: 0.0,
            y_target: 0.0,
            z_target: 0.0,
            target: None,
            retarget_time: 0,
            o_charge: 0,
            charge: 0,
        }
    }

    /// `canReach(x, y, z, dist)`: nothing in the way, block by block, to its float target.
    fn can_reach(&self, level: &Level, dist: f64) -> bool {
        let xa = (self.x_target - self.x) / dist;
        let ya = (self.y_target - self.y) / dist;
        let za = (self.z_target - self.z) / dist;
        let mut bb = self.bb;
        with_cubes(|boxes| {
            let mut i = 1;
            while (i as f64) < dist {
                bb.move_by(xa, ya, za);
                level.get_cubes_into(self, &bb, boxes);
                if !boxes.is_empty() {
                    return false;
                }
                i += 1;
            }
            true
        })
    }
}

impl Entity for Ghast {
    crate::entity_common!(EntityKind::Ghast);
    crate::entity_as_mob!();

    fn tick(&mut self, level: &mut Level) {
        mob::mob_tick(self, level);
        let current = self.entity_data.get_byte(16);
        self.texture_name = if current == 1 { "/mob/ghast_fire.png" } else { "/mob/ghast.png" };
    }
}

impl Mob for Ghast {
    crate::mob_common!();

    fn update_ai(&mut self, level: &mut Level) {
        if !level.is_online && level.difficulty == 0 {
            self.remove(level);
        }
        mob::mob_check_despawn(self, level);
        self.o_charge = self.charge;
        let xd = self.x_target - self.x;
        let yd = self.y_target - self.y;
        let zd = self.z_target - self.z;
        let dd = mth::sqrt_f64(xd * xd + yd * yd + zd * zd) as f64;
        if dd < 1.0 || dd > 60.0 {
            self.x_target = self.x + ((self.random.next_float() * 2.0 - 1.0) * 16.0) as f64;
            self.y_target = self.y + ((self.random.next_float() * 2.0 - 1.0) * 16.0) as f64;
            self.z_target = self.z + ((self.random.next_float() * 2.0 - 1.0) * 16.0) as f64;
        }
        let floated = self.float_duration;
        self.float_duration -= 1;
        if floated <= 0 {
            self.float_duration = self.float_duration + self.random.next_int_bounded(5) + 2;
            if self.can_reach(level, dd) {
                self.xd += xd / dd * 0.1;
                self.yd += yd / dd * 0.1;
                self.zd += zd / dd * 0.1;
            } else {
                self.x_target = self.x;
                self.y_target = self.y;
                self.z_target = self.z;
            }
        }

        if self.target.is_some_and(|t| is_removed(level, t)) {
            self.target = None;
        }
        let retarget = self.target.is_none() || {
            self.retarget_time -= 1;
            self.retarget_time < 0
        };
        if retarget {
            self.target = level.get_nearest_player(self, 100.0);
            if self.target.is_some() {
                self.retarget_time = 20;
            }
        }

        let max_dist = 64.0;
        let in_range = self
            .target
            .and_then(|t| level.entities.get(t))
            .filter(|t| t.base().distance_to_sqr(self) < max_dist * max_dist)
            .map(|t| (t.base().id, t.base().x, t.base().bb.y0, t.base().bb_height, t.base().z));
        if let Some((target, tx, ty0, t_height, tz)) = in_range {
            let xdd = tx - self.x;
            let ydd = ty0 + (t_height / 2.0) as f64 - (self.y + (self.bb_height / 2.0) as f64);
            let zdd = tz - self.z;
            self.y_rot = -(atan2(xdd, zdd) as f32) * 180.0 / PI;
            self.y_body_rot = self.y_rot;
            if mob_can_see_id(self, level, target) {
                if self.charge == 10 {
                    let pitch = (self.random.next_float() - self.random.next_float()) * 0.2 + 1.0;
                    play_sound(level, self, "mob.ghast.charge", self.get_sound_volume(), pitch);
                }
                self.charge += 1;
                if self.charge == 20 {
                    let pitch = (self.random.next_float() - self.random.next_float()) * 0.2 + 1.0;
                    play_sound(level, self, "mob.ghast.fireball", self.get_sound_volume(), pitch);
                    let mut fireball = Fireball::new(level, self, xdd, ydd, zdd);
                    let d = 4.0;
                    let p = mob_get_view_vector(self, 1.0);
                    // Only the place is moved, not the box, as in Java.
                    fireball.x = self.x + p.x * d;
                    fireball.y = self.y + (self.bb_height / 2.0) as f64 + 0.5;
                    fireball.z = self.z + p.z * d;
                    level.add_entity(Box::new(fireball));
                    self.charge = -40;
                }
            } else if self.charge > 0 {
                self.charge -= 1;
            }
        } else {
            self.y_rot = -(atan2(self.xd, self.zd) as f32) * 180.0 / PI;
            self.y_body_rot = self.y_rot;
            if self.charge > 0 {
                self.charge -= 1;
            }
        }

        if !level.is_online {
            let old = self.entity_data.get_byte(16);
            let current = if self.charge > 10 { 1 } else { 0 };
            if old != current {
                self.entity_data.set_byte(16, current);
            }
        }
    }

    fn travel(&mut self, level: &mut Level, xa: f32, ya: f32) {
        flying_mob::flying_mob_travel(self, level, xa, ya);
    }

    fn get_ambient_sound(&mut self) -> Option<&'static str> {
        Some("mob.ghast.moan")
    }

    fn get_hurt_sound(&self) -> Option<&'static str> {
        Some("mob.ghast.scream")
    }

    fn get_death_sound(&self) -> Option<&'static str> {
        Some("mob.ghast.death")
    }

    fn get_death_loot(&self) -> i32 {
        item::SULPHUR
    }

    fn get_sound_volume(&self) -> f32 {
        10.0
    }

    fn can_spawn(&mut self, level: &mut Level) -> bool {
        self.random.next_int_bounded(20) == 0 && mob::mob_can_spawn(self, level) && level.difficulty > 0
    }

    fn get_max_spawn_cluster_size(&self) -> i32 {
        1
    }
}
