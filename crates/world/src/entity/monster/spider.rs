//! `world.entity.monster.Spider`: wide and low, climbs walls, leaps at its target, and in the light leaves players be.

use super::monster::{self, Monster, MonsterBase};
use crate::entity::entity::entity_get_brightness;
use crate::entity::{Entity, EntityBase, EntityKind, Mob, PathfinderMob};
use crate::ids::item;
use crate::level::Level;
use pc_core::{EntityId, mth};

/// See the module docs.
#[derive(Clone, Debug)]
pub struct Spider {
    pub monster: MonsterBase,
}

crate::entity_deref!(Spider, monster, MonsterBase);

impl Spider {
    /// `new Spider(level)`.
    pub fn new(level: &Level) -> Self {
        let mut m = MonsterBase::new(EntityBase::new(level.next_entity_id()));
        m.texture_name = "/mob/spider.png";
        m.set_size(1.4, 0.9);
        m.run_speed = 0.8;
        Spider { monster: m }
    }
}

impl Entity for Spider {
    crate::entity_common!(EntityKind::Spider);
    crate::entity_as_monster!();

    fn get_ride_height(&self) -> f64 {
        self.bb_height as f64 * 0.75 - 0.5
    }

    fn make_step_sound(&self) -> bool {
        false
    }
}

impl Mob for Spider {
    crate::mob_common!();

    fn get_ambient_sound(&mut self) -> Option<&'static str> {
        Some("mob.spider")
    }

    fn get_hurt_sound(&self) -> Option<&'static str> {
        Some("mob.spider")
    }

    fn get_death_sound(&self) -> Option<&'static str> {
        Some("mob.spiderdeath")
    }

    fn get_death_loot(&self) -> i32 {
        item::STRING
    }

    /// It climbs any wall it walks into.
    fn on_ladder(&self, level: &Level) -> bool {
        let _ = level;
        self.horizontal_collision
    }
}

impl PathfinderMob for Spider {
    crate::pathfinder_mob_common!();

    /// The nearest player within 16 blocks, seen or not, but only in the dark.
    fn find_attack_target(&mut self, level: &mut Level) -> Option<EntityId> {
        let br = entity_get_brightness(self, level);
        if br < 0.5 { level.get_nearest_player(self, 16.0) } else { None }
    }

    /// In the light it may lose interest; between 2 and 6 blocks it may leap; otherwise it bites.
    fn check_hurt_target(&mut self, level: &mut Level, target: EntityId, d: f32) {
        let br = entity_get_brightness(self, level);
        if br > 0.5 && self.random.next_int_bounded(100) == 0 {
            self.attack_target = None;
        } else if !(d > 2.0) || !(d < 6.0) || self.random.next_int_bounded(10) != 0 {
            monster::monster_check_hurt_target(self, level, target, d);
        } else if self.on_ground {
            let Some(t) = level.entities.get(target) else { return };
            let xdd = t.base().x - self.x;
            let zdd = t.base().z - self.z;
            let dd = mth::sqrt_f64(xdd * xdd + zdd * zdd);
            self.xd = xdd / dd as f64 * 0.5 * 0.8f32 as f64 + self.xd * 0.2f32 as f64;
            self.zd = zdd / dd as f64 * 0.5 * 0.8f32 as f64 + self.zd * 0.2f32 as f64;
            self.yd = 0.4f32 as f64;
        }
    }
}

impl Monster for Spider {
    crate::monster_common!();
}
