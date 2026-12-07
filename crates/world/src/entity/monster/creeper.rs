//! `world.entity.monster.Creeper`: swells near its target and explodes; struck by lightning it is powered and explodes
//! twice as hard. Data 16 is its swell direction (-1 or 1), data 17 whether it is powered.

use super::monster::{self, Monster, MonsterBase};
use crate::entity::entity::{Source, play_sound, spawn_at_location};
use crate::entity::{Entity, EntityBase, EntityKind, Mob, PathfinderMob};
use crate::ids::item;
use crate::level::Level;
use pc_core::EntityId;
use pc_nbt::CompoundTag;

/// See the module docs.
#[derive(Clone, Debug)]
pub struct Creeper {
    pub monster: MonsterBase,
    pub swell: i32,
    pub old_swell: i32,
}

crate::entity_deref!(Creeper, monster, MonsterBase);

impl Creeper {
    /// `new Creeper(level)`.
    pub fn new(level: &Level) -> Self {
        let mut entity = EntityBase::new(level.next_entity_id());
        entity.entity_data.define_byte(16, -1);
        entity.entity_data.define_byte(17, 0);
        let mut m = MonsterBase::new(entity);
        m.texture_name = "/mob/creeper.png";
        Creeper { monster: m, swell: 0, old_swell: 0 }
    }

    /// `isPowered`.
    pub fn is_powered(&self) -> bool {
        self.entity_data.get_byte(17) == 1
    }

    /// `getSwelling(a)`: how far it has swelled, 0 to about 1.07.
    pub fn get_swelling(&self, a: f32) -> f32 {
        (self.old_swell as f32 + (self.swell - self.old_swell) as f32 * a) / 28.0
    }

    /// `getFlash(a)` (PrimeCraft): how white it flashes, 0 to 1. On for every other tenth of the swelling as in
    /// b1.7.3, but fading in and out over about a tick.
    pub fn get_flash(&self, a: f32) -> f32 {
        let step = self.get_swelling(a) * 10.0;
        let mut within = step - 2.0 * pc_core::mth::floor(step / 2.0) as f32;
        if within < 0.5 {
            within += 2.0;
        }
        smooth(0.85, 1.15, within) * (1.0 - smooth(1.8, 2.2, within))
    }

    fn get_swell_dir(&self) -> i32 {
        self.entity_data.get_byte(16) as i32
    }

    fn set_swell_dir(&mut self, dir: i32) {
        self.entity_data.set_byte(16, dir as i8);
    }

    /// Shrinks back a tick's worth.
    fn unswell(&mut self) {
        self.set_swell_dir(-1);
        self.swell -= 1;
        if self.swell < 0 {
            self.swell = 0;
        }
    }
}

/// `smooth(from, to, x)`: smoothstep, in floats.
fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = 0.0f32.max(1.0f32.min((x - from) / (to - from)));
    t * t * (3.0 - 2.0 * t)
}

impl Entity for Creeper {
    crate::entity_common!(EntityKind::Creeper);
    crate::entity_as_monster!();

    fn tick(&mut self, level: &mut Level) {
        self.old_swell = self.swell;
        if level.is_online {
            let swell_dir = self.get_swell_dir();
            if swell_dir > 0 && self.swell == 0 {
                play_sound(level, self, "random.fuse", 1.0, 0.5);
            }
            self.swell += swell_dir;
            if self.swell < 0 {
                self.swell = 0;
            }
            if self.swell >= 30 {
                self.swell = 30;
            }
        }
        monster::monster_tick(self, level);
        if self.attack_target.is_none() && self.swell > 0 {
            self.unswell();
        }
    }

    fn add_additional_save_data(&self, tag: &mut CompoundTag) {
        crate::entity::mob::mob_add_additional_save_data(self, tag);
        if self.entity_data.get_byte(17) == 1 {
            tag.put_boolean("powered", true);
        }
    }

    fn read_additional_save_data(&mut self, tag: &CompoundTag) {
        crate::entity::mob::mob_read_additional_save_data(self, tag);
        self.entity_data.set_byte(17, if tag.get_boolean("powered") { 1 } else { 0 });
    }

    /// Lightning powers it.
    fn lightning_hit(&mut self, level: &mut Level) {
        crate::entity::entity::entity_lightning_hit(self, level);
        self.entity_data.set_byte(17, 1);
    }
}

impl Mob for Creeper {
    crate::mob_common!();

    fn get_hurt_sound(&self) -> Option<&'static str> {
        Some("mob.creeper")
    }

    fn get_death_sound(&self) -> Option<&'static str> {
        Some("mob.creeperdeath")
    }

    /// A skeleton's arrow that kills it leaves a record.
    fn die(&mut self, level: &mut Level, source: Source<'_>) {
        let by_skeleton = source.kind(self.kind()) == Some(EntityKind::Skeleton);
        crate::entity::mob::mob_die(self, level, source);
        if by_skeleton {
            let record = item::RECORD_01 + self.random.next_int_bounded(2);
            spawn_at_location(level, self, record, 1, 0.0);
        }
    }

    fn get_death_loot(&self) -> i32 {
        item::SULPHUR
    }
}

impl PathfinderMob for Creeper {
    crate::pathfinder_mob_common!();

    /// Within 3 blocks it starts to swell (and keeps on within 7); after 30 ticks it explodes.
    fn check_hurt_target(&mut self, level: &mut Level, target: EntityId, d: f32) {
        let _ = target;
        if level.is_online {
            return;
        }
        let swell_dir = self.get_swell_dir();
        if swell_dir <= 0 && d < 3.0 || swell_dir > 0 && d < 7.0 {
            if self.swell == 0 {
                play_sound(level, self, "random.fuse", 1.0, 0.5);
            }
            self.set_swell_dir(1);
            self.swell += 1;
            if self.swell >= 30 {
                let r = if self.is_powered() { 6.0 } else { 3.0 };
                let (id, x, y, z) = (self.id, self.x, self.y, self.z);
                level.explode(Some(id), x, y, z, r, false);
                self.remove(level);
            }
            self.hold_ground = true;
        } else {
            self.unswell();
        }
    }

    fn check_cant_see_target(&mut self, level: &mut Level, target: EntityId, d: f32) {
        let _ = (target, d);
        if !level.is_online && self.swell > 0 {
            self.unswell();
        }
    }
}

impl Monster for Creeper {
    crate::monster_common!();
}
