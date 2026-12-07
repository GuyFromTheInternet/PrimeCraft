//! `world.entity.monster.Giant`: a zombie six times the size, that hits for 50. It never spawns on its own.

use super::monster::{Monster, MonsterBase};
use crate::entity::{Entity, EntityBase, EntityKind, Mob, PathfinderMob};
use crate::level::{Level, LevelSource};

/// See the module docs.
#[derive(Clone, Debug)]
pub struct Giant {
    pub monster: MonsterBase,
}

crate::entity_deref!(Giant, monster, MonsterBase);

impl Giant {
    /// `new Giant(level)`.
    pub fn new(level: &Level) -> Self {
        let mut m = MonsterBase::new(EntityBase::new(level.next_entity_id()));
        m.texture_name = "/mob/zombie.png";
        m.run_speed = 0.5;
        m.attack_damage = 50;
        m.health *= 10;
        m.height_offset *= 6.0;
        let (w, h) = (m.bb_width * 6.0, m.bb_height * 6.0);
        m.set_size(w, h);
        Giant { monster: m }
    }
}

impl Entity for Giant {
    crate::entity_common!(EntityKind::Giant);
    crate::entity_as_monster!();
}

impl Mob for Giant {
    crate::mob_common!();
}

impl PathfinderMob for Giant {
    crate::pathfinder_mob_common!();

    /// Unlike other monsters, it likes the light.
    fn get_walk_target_value(&self, level: &Level, x: i32, y: i32, z: i32) -> f32 {
        level.get_brightness(x, y, z) - 0.5
    }
}

impl Monster for Giant {
    crate::monster_common!();
}
