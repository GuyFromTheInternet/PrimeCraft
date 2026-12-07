//! `world.entity.monster.PigZombie`: the zombie pigman. Peaceful until a player hits one; then every pigman within 32
//! blocks turns on that player, for good (b1.7.3 never counts the anger down).

use super::monster::{self, Monster, MonsterBase};
use super::zombie::{zombie_ai_step, zombie_base};
use crate::entity::entity::{Source, play_sound, with_cubes};
use crate::entity::{Entity, EntityBase, EntityKind, Mob, PathfinderMob};
use crate::ids::item;
use crate::item::ItemStack;
use crate::level::Level;
use pc_core::EntityId;
use pc_nbt::CompoundTag;

/// See the module docs.
#[derive(Clone, Debug)]
pub struct PigZombie {
    pub monster: MonsterBase,
    pub anger_time: i32,
    pub play_angry_sound_in: i32,
}

crate::entity_deref!(PigZombie, monster, MonsterBase);

impl PigZombie {
    /// `new PigZombie(level)`.
    pub fn new(level: &Level) -> Self {
        let mut m = zombie_base(EntityBase::new(level.next_entity_id()));
        m.texture_name = "/mob/pigzombie.png";
        m.run_speed = 0.5;
        m.attack_damage = 5;
        m.fire_immune = true;
        PigZombie { monster: m, anger_time: 0, play_angry_sound_in: 0 }
    }

    /// `alert(target)`: angry at `target` for 400 to 799 ticks' worth of anger, and grunts within two seconds.
    pub fn alert(&mut self, target: EntityId) {
        self.attack_target = Some(target);
        self.anger_time = 400 + self.random.next_int_bounded(400);
        self.play_angry_sound_in = self.random.next_int_bounded(40);
    }
}

impl Entity for PigZombie {
    crate::entity_common!(EntityKind::PigZombie);
    crate::entity_as_monster!();

    fn tick(&mut self, level: &mut Level) {
        self.run_speed = if self.attack_target.is_some() { 0.95 } else { 0.5 };
        if self.play_angry_sound_in > 0 {
            self.play_angry_sound_in -= 1;
            if self.play_angry_sound_in == 0 {
                let volume = self.get_sound_volume() * 2.0;
                let pitch = ((self.random.next_float() - self.random.next_float()) * 0.2 + 1.0) * 1.8;
                play_sound(level, self, "mob.zombiepig.zpigangry", volume, pitch);
            }
        }
        monster::monster_tick(self, level);
    }

    /// A player's hit alerts every pigman within 32 blocks, then this one.
    fn hurt(&mut self, level: &mut Level, source: Source<'_>, damage: i32) -> bool {
        if let Source::Entity(e) = &source {
            if e.is_player() {
                let attacker = e.base().id;
                let bb = self.bb.grow(32.0, 32.0, 32.0);
                crate::level::with_entity_query(|nearby| {
                    level.get_entities_into(Some(self.id), &bb, nearby);
                    for &id in nearby.iter() {
                        if let Some(pz) = level.entities.get_mut(id).and_then(|e| e.downcast_mut::<PigZombie>()) {
                            pz.alert(attacker);
                        }
                    }
                });
                self.alert(attacker);
            }
        }
        monster::monster_hurt(self, level, source, damage)
    }

    fn add_additional_save_data(&self, tag: &mut CompoundTag) {
        crate::entity::mob::mob_add_additional_save_data(self, tag);
        tag.put_short("Anger", self.anger_time as i16);
    }

    fn read_additional_save_data(&mut self, tag: &CompoundTag) {
        crate::entity::mob::mob_read_additional_save_data(self, tag);
        self.anger_time = tag.get_short("Anger") as i32;
    }
}

impl Mob for PigZombie {
    crate::mob_common!();

    fn ai_step(&mut self, level: &mut Level) {
        zombie_ai_step(self, level);
    }

    /// Anywhere clear and dry, except on peaceful.
    fn can_spawn(&mut self, level: &mut Level) -> bool {
        let bb = self.bb;
        level.difficulty > 0
            && level.is_unobstructed(&bb)
            && with_cubes(|boxes| {
                level.get_cubes_into(self, &bb, boxes);
                boxes.is_empty()
            })
            && !level.contains_any_liquid(&bb)
    }

    fn get_ambient_sound(&mut self) -> Option<&'static str> {
        Some("mob.zombiepig.zpig")
    }

    fn get_hurt_sound(&self) -> Option<&'static str> {
        Some("mob.zombiepig.zpighurt")
    }

    fn get_death_sound(&self) -> Option<&'static str> {
        Some("mob.zombiepig.zpigdeath")
    }

    fn get_death_loot(&self) -> i32 {
        item::PORK_CHOP_COOKED
    }

    fn get_carried_item(&self) -> Option<ItemStack> {
        Some(ItemStack::new(item::SWORD_GOLD, 1, 0))
    }
}

impl PathfinderMob for PigZombie {
    crate::pathfinder_mob_common!();

    fn find_attack_target(&mut self, level: &mut Level) -> Option<EntityId> {
        if self.anger_time == 0 { None } else { monster::monster_find_attack_target(self, level) }
    }
}

impl Monster for PigZombie {
    crate::monster_common!();
}
