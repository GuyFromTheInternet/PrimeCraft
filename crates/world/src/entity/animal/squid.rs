//! `world.entity.animal.Squid`: swims in spurts toward a random heading, and drops ink sacs. Out of water it flops.

use super::animal::animal_base;
use crate::entity::entity::{entity_move, spawn_stack_at_location};
use crate::entity::mob;
use crate::entity::pathfinder_mob::PathfinderMobBase;
use crate::entity::player::Player;
use crate::entity::{Entity, EntityBase, EntityKind, Mob, PathfinderMob};
use crate::ids::item;
use crate::item::ItemStack;
use crate::level::Level;
use crate::material;
use pc_core::java::atan2;
use pc_core::mth;
use std::f32::consts::PI;

/// See the module docs.
#[derive(Clone, Debug)]
pub struct Squid {
    pub pathfinder: PathfinderMobBase,
    pub x_body_rot: f32,
    pub x_body_rot_o: f32,
    pub z_body_rot: f32,
    pub z_body_rot_o: f32,
    pub tentacle_movement: f32,
    pub old_tentacle_movement: f32,
    pub tentacle_angle: f32,
    pub old_tentacle_angle: f32,
    pub speed: f32,
    pub tentacle_speed: f32,
    pub rotate_speed: f32,
    pub tx: f32,
    pub ty: f32,
    pub tz: f32,
}

crate::entity_deref!(Squid, pathfinder, PathfinderMobBase);

impl Squid {
    /// `new Squid(level)`.
    pub fn new(level: &Level) -> Self {
        let mut p = animal_base(EntityBase::new(level.next_entity_id()));
        p.texture_name = "/mob/squid.png";
        p.set_size(0.95, 0.95);
        let tentacle_speed = 1.0 / (p.random.next_float() + 1.0) * 0.2;
        Squid {
            pathfinder: p,
            x_body_rot: 0.0,
            x_body_rot_o: 0.0,
            z_body_rot: 0.0,
            z_body_rot_o: 0.0,
            tentacle_movement: 0.0,
            old_tentacle_movement: 0.0,
            tentacle_angle: 0.0,
            old_tentacle_angle: 0.0,
            speed: 0.0,
            tentacle_speed,
            rotate_speed: 0.0,
            tx: 0.0,
            ty: 0.0,
            tz: 0.0,
        }
    }
}

impl Entity for Squid {
    crate::entity_common!(EntityKind::Squid);
    crate::entity_as_pathfinder_mob!();

    fn interact(&mut self, level: &mut Level, player: &mut dyn Player) -> bool {
        let _ = (level, player);
        false
    }

    /// It looks for water again, in a box 0.6 shorter, and the water pushes it again.
    fn is_was_in_water(&mut self, level: &mut Level) -> bool {
        let bb = self.bb.grow(0.0, -0.6f32 as f64, 0.0);
        level.check_and_handle_water(&bb, &material::WATER, self)
    }
}

impl Mob for Squid {
    crate::mob_common!();

    fn get_ambient_sound(&mut self) -> Option<&'static str> {
        None
    }

    fn get_hurt_sound(&self) -> Option<&'static str> {
        None
    }

    fn get_death_sound(&self) -> Option<&'static str> {
        None
    }

    fn get_sound_volume(&self) -> f32 {
        0.4
    }

    fn get_death_loot(&self) -> i32 {
        0
    }

    /// One to three ink sacs.
    fn drop_death_loot(&mut self, level: &mut Level) {
        let count = self.random.next_int_bounded(3) + 1;
        for _ in 0..count {
            spawn_stack_at_location(level, self, ItemStack::new(item::DYE_POWDER, 1, 0), 0.0);
        }
    }

    fn ai_step(&mut self, level: &mut Level) {
        mob::mob_ai_step(self, level);
        self.x_body_rot_o = self.x_body_rot;
        self.z_body_rot_o = self.z_body_rot;
        self.old_tentacle_movement = self.tentacle_movement;
        self.old_tentacle_angle = self.tentacle_angle;
        self.tentacle_movement += self.tentacle_speed;
        let two_pi = (std::f64::consts::PI * 2.0) as f32;
        if self.tentacle_movement > two_pi {
            self.tentacle_movement -= two_pi;
            if self.random.next_int_bounded(10) == 0 {
                self.tentacle_speed = 1.0 / (self.random.next_float() + 1.0) * 0.2;
            }
        }
        if self.is_was_in_water(level) {
            if self.tentacle_movement < PI {
                let a = self.tentacle_movement / PI;
                self.tentacle_angle = mth::sin(a * a * PI) * PI * 0.25;
                if a as f64 > 0.75 {
                    self.speed = 1.0;
                    self.rotate_speed = 1.0;
                } else {
                    self.rotate_speed *= 0.8;
                }
            } else {
                self.tentacle_angle = 0.0;
                self.speed *= 0.9;
                self.rotate_speed *= 0.99;
            }
            if !self.interpolate_only {
                self.xd = (self.tx * self.speed) as f64;
                self.yd = (self.ty * self.speed) as f64;
                self.zd = (self.tz * self.speed) as f64;
            }
            let dd = mth::sqrt_f64(self.xd * self.xd + self.zd * self.zd);
            self.y_body_rot += (-(atan2(self.xd, self.zd) as f32) * 180.0 / PI - self.y_body_rot) * 0.1;
            self.y_rot = self.y_body_rot;
            self.z_body_rot += PI * self.rotate_speed * 1.5;
            self.x_body_rot += (-(atan2(dd as f64, self.yd) as f32) * 180.0 / PI - self.x_body_rot) * 0.1;
        } else {
            self.tentacle_angle = mth::abs(mth::sin(self.tentacle_movement)) * PI * 0.25;
            if !self.interpolate_only {
                self.xd = 0.0;
                self.yd -= 0.08;
                self.yd *= 0.98f32 as f64;
                self.zd = 0.0;
            }
            self.x_body_rot = (self.x_body_rot as f64 + (-90.0 - self.x_body_rot) as f64 * 0.02) as f32;
        }
    }

    /// It moves only as its own motion takes it.
    fn travel(&mut self, level: &mut Level, xa: f32, ya: f32) {
        let _ = (xa, ya);
        let (xd, yd, zd) = (self.xd, self.yd, self.zd);
        entity_move(self, level, xd, yd, zd);
    }

    /// A new heading now and then, or when out of water or without one.
    fn update_ai(&mut self, level: &mut Level) {
        if self.random.next_int_bounded(50) == 0
            || !self.was_in_water
            || self.tx == 0.0 && self.ty == 0.0 && self.tz == 0.0
        {
            let angle = self.random.next_float() * PI * 2.0;
            self.tx = mth::cos(angle) * 0.2;
            self.ty = -0.1 + self.random.next_float() * 0.2;
            self.tz = mth::sin(angle) * 0.2;
        }
        mob::mob_check_despawn(self, level);
    }
}

impl PathfinderMob for Squid {
    crate::pathfinder_mob_common!();
}
