//! `world.entity.monster.Zombie`: a slow monster that burns in daylight and hits for 5.

use super::monster::{self, Monster, MonsterBase};
use crate::entity::{Entity, EntityBase, EntityKind, Mob, PathfinderMob};
use crate::ids::item;
use crate::level::Level;

/// See the module docs.
#[derive(Clone, Debug)]
pub struct Zombie {
    pub monster: MonsterBase,
}

crate::entity_deref!(Zombie, monster, MonsterBase);

impl Zombie {
    /// `new Zombie(level)`.
    pub fn new(level: &Level) -> Self {
        Zombie { monster: zombie_base(EntityBase::new(level.next_entity_id())) }
    }
}

/// `Zombie`'s constructor, for it and the zombie pigman.
pub fn zombie_base(entity: EntityBase) -> MonsterBase {
    let mut m = MonsterBase::new(entity);
    m.texture_name = "/mob/zombie.png";
    m.run_speed = 0.5;
    m.attack_damage = 5;
    m
}

/// `Zombie.aiStep`: burns in daylight, then the monster's step.
pub fn zombie_ai_step(m: &mut dyn Monster, level: &mut Level) {
    monster::burn_in_daylight(m, level);
    monster::monster_ai_step(m, level);
}

impl Entity for Zombie {
    crate::entity_common!(EntityKind::Zombie);
    crate::entity_as_monster!();
}

impl Mob for Zombie {
    crate::mob_common!();

    fn ai_step(&mut self, level: &mut Level) {
        zombie_ai_step(self, level);
    }

    fn get_ambient_sound(&mut self) -> Option<&'static str> {
        Some("mob.zombie")
    }

    fn get_hurt_sound(&self) -> Option<&'static str> {
        Some("mob.zombiehurt")
    }

    fn get_death_sound(&self) -> Option<&'static str> {
        Some("mob.zombiedeath")
    }

    fn get_death_loot(&self) -> i32 {
        item::FEATHER
    }
}

impl PathfinderMob for Zombie {
    crate::pathfinder_mob_common!();
}

impl Monster for Zombie {
    crate::monster_common!();
}
