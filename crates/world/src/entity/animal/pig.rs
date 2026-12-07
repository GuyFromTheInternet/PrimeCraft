//! `world.entity.animal.Pig`: ridden when saddled, and turned into a zombie pigman by lightning. Data 16 bit 1 is the
//! saddle.

use super::animal::animal_base;
use crate::entity::entity::entity_ride;
use crate::entity::mob;
use crate::entity::monster::pig_zombie::PigZombie;
use crate::entity::pathfinder_mob::PathfinderMobBase;
use crate::entity::player::{Player, PlayerStat};
use crate::entity::{Entity, EntityBase, EntityKind, Mob, PathfinderMob};
use crate::ids::item;
use crate::level::Level;
use pc_nbt::CompoundTag;

/// See the module docs.
#[derive(Clone, Debug)]
pub struct Pig {
    pub pathfinder: PathfinderMobBase,
}

crate::entity_deref!(Pig, pathfinder, PathfinderMobBase);

impl Pig {
    /// `new Pig(level)`.
    pub fn new(level: &Level) -> Self {
        let mut entity = EntityBase::new(level.next_entity_id());
        entity.entity_data.define_byte(16, 0);
        let mut p = animal_base(entity);
        p.texture_name = "/mob/pig.png";
        p.set_size(0.9, 0.9);
        Pig { pathfinder: p }
    }

    /// `hasSaddle`.
    pub fn has_saddle(&self) -> bool {
        (self.entity_data.get_byte(16) & 1) != 0
    }

    /// `setSaddle`.
    pub fn set_saddle(&mut self, value: bool) {
        self.entity_data.set_byte(16, if value { 1 } else { 0 });
    }
}

impl Entity for Pig {
    crate::entity_common!(EntityKind::Pig);
    crate::entity_as_pathfinder_mob!();

    fn add_additional_save_data(&self, tag: &mut CompoundTag) {
        mob::mob_add_additional_save_data(self, tag);
        tag.put_boolean("Saddle", self.has_saddle());
    }

    fn read_additional_save_data(&mut self, tag: &CompoundTag) {
        mob::mob_read_additional_save_data(self, tag);
        self.set_saddle(tag.get_boolean("Saddle"));
    }

    /// A saddled pig carries the player, unless someone else rides it.
    fn interact(&mut self, level: &mut Level, player: &mut dyn Player) -> bool {
        let player_id = player.base().id;
        if !self.has_saddle() || level.is_online || self.rider.is_some() && self.rider != Some(player_id) {
            return false;
        }
        entity_ride(level, player.as_entity_mut(), Some(self.as_entity_mut()));
        true
    }

    /// Lightning turns it into a zombie pigman.
    fn lightning_hit(&mut self, level: &mut Level) {
        if !level.is_online {
            let mut e = PigZombie::new(level);
            e.move_to(self.x, self.y, self.z, self.y_rot, self.x_rot);
            level.add_entity(Box::new(e));
            self.remove(level);
        }
    }

    /// A player riding it who falls more than 5 blocks earns "When Pigs Fly".
    fn cause_fall_damage(&mut self, level: &mut Level, distance: f32) {
        mob::mob_cause_fall_damage(self, level, distance);
        if distance > 5.0 {
            if let Some(rider) = self.rider {
                if let Some(p) = level.entities.get_mut(rider).and_then(|e| e.as_player_mut()) {
                    p.award_stat(PlayerStat::FlyPig, 1);
                }
            }
        }
    }
}

impl Mob for Pig {
    crate::mob_common!();

    fn get_ambient_sound(&mut self) -> Option<&'static str> {
        Some("mob.pig")
    }

    fn get_hurt_sound(&self) -> Option<&'static str> {
        Some("mob.pig")
    }

    fn get_death_sound(&self) -> Option<&'static str> {
        Some("mob.pigdeath")
    }

    fn get_death_loot(&self) -> i32 {
        if self.on_fire > 0 { item::PORK_CHOP_COOKED } else { item::PORK_CHOP_RAW }
    }
}

impl PathfinderMob for Pig {
    crate::pathfinder_mob_common!();
}
