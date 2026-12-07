//! `world.entity.monster.Skeleton`: shoots arrows at its target from within 10 blocks, and burns in daylight.

use super::monster::{self, Monster, MonsterBase};
use crate::entity::entity::{play_sound, spawn_at_location};
use crate::entity::projectile::arrow::Arrow;
use crate::entity::{Entity, EntityBase, EntityKind, Mob, PathfinderMob};
use crate::ids::item;
use crate::item::ItemStack;
use crate::level::Level;
use pc_core::java::atan2;
use pc_core::{EntityId, mth};
use std::f32::consts::PI;

/// See the module docs.
#[derive(Clone, Debug)]
pub struct Skeleton {
    pub monster: MonsterBase,
}

crate::entity_deref!(Skeleton, monster, MonsterBase);

impl Skeleton {
    /// `new Skeleton(level)`.
    pub fn new(level: &Level) -> Self {
        let mut m = MonsterBase::new(EntityBase::new(level.next_entity_id()));
        m.texture_name = "/mob/skeleton.png";
        Skeleton { monster: m }
    }
}

impl Entity for Skeleton {
    crate::entity_common!(EntityKind::Skeleton);
    crate::entity_as_monster!();
}

impl Mob for Skeleton {
    crate::mob_common!();

    fn get_ambient_sound(&mut self) -> Option<&'static str> {
        Some("mob.skeleton")
    }

    fn get_hurt_sound(&self) -> Option<&'static str> {
        Some("mob.skeletonhurt")
    }

    fn get_death_sound(&self) -> Option<&'static str> {
        Some("mob.skeletonhurt")
    }

    fn ai_step(&mut self, level: &mut Level) {
        monster::burn_in_daylight(self, level);
        monster::monster_ai_step(self, level);
    }

    fn get_death_loot(&self) -> i32 {
        item::ARROW
    }

    /// Up to two arrows and up to two bones.
    fn drop_death_loot(&mut self, level: &mut Level) {
        let count = self.random.next_int_bounded(3);
        for _ in 0..count {
            spawn_at_location(level, self, item::ARROW, 1, 0.0);
        }
        let count = self.random.next_int_bounded(3);
        for _ in 0..count {
            spawn_at_location(level, self, item::BONE, 1, 0.0);
        }
    }

    fn get_carried_item(&self) -> Option<ItemStack> {
        Some(ItemStack::new(item::BOW, 1, 0))
    }
}

impl PathfinderMob for Skeleton {
    crate::pathfinder_mob_common!();

    /// Within 10 blocks it faces the target and shoots every 30 ticks.
    fn check_hurt_target(&mut self, level: &mut Level, target: EntityId, d: f32) {
        if !(d < 10.0) {
            return;
        }
        let Some(t) = level.entities.get(target) else { return };
        let (tx, ty, tz, head) = (t.base().x, t.base().y, t.base().z, t.get_head_height());
        let xd = tx - self.x;
        let zd = tz - self.z;
        if self.attack_time == 0 {
            let mut arrow = Arrow::new_shot(level, self);
            arrow.y += 1.4f32 as f64;
            let yd = ty + head as f64 - 0.2f32 as f64 - arrow.y;
            let yo = mth::sqrt_f64(xd * xd + zd * zd) * 0.2;
            let pitch = 1.0 / (self.random.next_float() * 0.4 + 0.8);
            play_sound(level, self, "random.bow", 1.0, pitch);
            let arrow_id = arrow.id;
            // Java added the arrow and then shot it, so the level heard of it before it moved.
            if level.add_entity(Box::new(arrow)) {
                if let Some(a) = level.entities.get_mut(arrow_id).and_then(|e| e.downcast_mut::<Arrow>()) {
                    a.shoot(xd, yd + yo as f64, zd, 0.6, 12.0);
                }
            }
            self.attack_time = 30;
        }
        self.y_rot = (atan2(zd, xd) * 180.0 / PI as f64) as f32 - 90.0;
        self.hold_ground = true;
    }
}

impl Monster for Skeleton {
    crate::monster_common!();
}
