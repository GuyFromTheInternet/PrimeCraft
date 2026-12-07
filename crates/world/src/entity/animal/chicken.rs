//! `world.entity.animal.Chicken`: flaps, falls slowly and takes no fall damage, and lays an egg every 5 to 10 minutes.

use super::animal::animal_base;
use crate::entity::entity::{play_sound, spawn_at_location};
use crate::entity::mob;
use crate::entity::pathfinder_mob::PathfinderMobBase;
use crate::entity::{Entity, EntityBase, EntityKind, Mob, PathfinderMob};
use crate::ids::item;
use crate::level::Level;

/// See the module docs.
#[derive(Clone, Debug)]
pub struct Chicken {
    pub pathfinder: PathfinderMobBase,
    pub sheared: bool,
    pub flap: f32,
    pub flap_speed: f32,
    pub o_flap_speed: f32,
    pub o_flap: f32,
    pub flapping: f32,
    pub egg_time: i32,
}

crate::entity_deref!(Chicken, pathfinder, PathfinderMobBase);

impl Chicken {
    /// `new Chicken(level)`.
    pub fn new(level: &Level) -> Self {
        let mut p = animal_base(EntityBase::new(level.next_entity_id()));
        p.texture_name = "/mob/chicken.png";
        p.set_size(0.3, 0.4);
        p.health = 4;
        let egg_time = p.random.next_int_bounded(6000) + 6000;
        Chicken {
            pathfinder: p,
            sheared: false,
            flap: 0.0,
            flap_speed: 0.0,
            o_flap_speed: 0.0,
            o_flap: 0.0,
            flapping: 1.0,
            egg_time,
        }
    }
}

impl Entity for Chicken {
    crate::entity_common!(EntityKind::Chicken);
    crate::entity_as_pathfinder_mob!();

    fn cause_fall_damage(&mut self, level: &mut Level, distance: f32) {
        let _ = (level, distance);
    }
}

impl Mob for Chicken {
    crate::mob_common!();

    fn ai_step(&mut self, level: &mut Level) {
        mob::mob_ai_step(self, level);
        self.o_flap = self.flap;
        self.o_flap_speed = self.flap_speed;
        self.flap_speed = (self.flap_speed as f64 + (if self.on_ground { -1 } else { 4 }) as f64 * 0.3) as f32;
        if self.flap_speed < 0.0 {
            self.flap_speed = 0.0;
        }
        if self.flap_speed > 1.0 {
            self.flap_speed = 1.0;
        }
        if !self.on_ground && self.flapping < 1.0 {
            self.flapping = 1.0;
        }
        self.flapping = (self.flapping as f64 * 0.9) as f32;
        if !self.on_ground && self.yd < 0.0 {
            self.yd *= 0.6;
        }
        self.flap += self.flapping * 2.0;
        if !level.is_online && {
            self.egg_time -= 1;
            self.egg_time <= 0
        } {
            let pitch = (self.random.next_float() - self.random.next_float()) * 0.2 + 1.0;
            play_sound(level, self, "mob.chickenplop", 1.0, pitch);
            spawn_at_location(level, self, item::EGG, 1, 0.0);
            self.egg_time = self.random.next_int_bounded(6000) + 6000;
        }
    }

    fn get_ambient_sound(&mut self) -> Option<&'static str> {
        Some("mob.chicken")
    }

    fn get_hurt_sound(&self) -> Option<&'static str> {
        Some("mob.chickenhurt")
    }

    fn get_death_sound(&self) -> Option<&'static str> {
        Some("mob.chickenhurt")
    }

    fn get_death_loot(&self) -> i32 {
        item::FEATHER
    }
}

impl PathfinderMob for Chicken {
    crate::pathfinder_mob_common!();
}
