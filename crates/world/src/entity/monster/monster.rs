//! `world.entity.monster.Monster`: a pathfinding mob that hunts players in the dark, hits what it reaches, and leaves
//! a peaceful level. [`MonsterBase`] holds its field, [`Monster`] is the class, and the `monster_*` functions are its
//! bodies.

use crate::entity::entity::{Entity, EntityBase, Source, entity_get_brightness};
use crate::entity::mob::{self, MobBase, mob_can_see_id};
use crate::entity::pathfinder_mob::{self, PathfinderMob, PathfinderMobBase};
use crate::level::{Level, LevelSource};
use crate::light::LightLayer;
use pc_core::{EntityId, mth};
use std::ops::{Deref, DerefMut};

/// `Monster`'s field, over [`PathfinderMobBase`].
#[derive(Clone, Debug)]
pub struct MonsterBase {
    pub pathfinder: PathfinderMobBase,
    pub attack_damage: i32,
}

impl MonsterBase {
    /// `new Monster(level)` after `Entity`'s constructor: 20 health, 2 damage.
    pub fn new(entity: EntityBase) -> Self {
        let mut mob = MobBase::new(entity);
        mob.health = 20;
        MonsterBase { pathfinder: PathfinderMobBase::new(mob), attack_damage: 2 }
    }
}

impl Deref for MonsterBase {
    type Target = PathfinderMobBase;

    fn deref(&self) -> &PathfinderMobBase {
        &self.pathfinder
    }
}

impl DerefMut for MonsterBase {
    fn deref_mut(&mut self) -> &mut PathfinderMobBase {
        &mut self.pathfinder
    }
}

/// A `Monster` subclass.
pub trait Monster: PathfinderMob {
    fn monster(&self) -> &MonsterBase;

    fn monster_mut(&mut self) -> &mut MonsterBase;
}

/// Implements [`Monster::monster`], [`Monster::monster_mut`] and [`PathfinderMob`]'s and [`crate::entity::Mob`]'s base
/// accessors for a struct that derefs to [`MonsterBase`].
#[macro_export]
macro_rules! monster_common {
    () => {
        fn monster(&self) -> &$crate::entity::monster::MonsterBase {
            self
        }

        fn monster_mut(&mut self) -> &mut $crate::entity::monster::MonsterBase {
            self
        }
    };
}

/// `Monster.aiStep`: idle time runs faster in the light.
pub fn monster_ai_step(m: &mut dyn Monster, level: &mut Level) {
    let br = entity_get_brightness(m.base(), level);
    if br > 0.5 {
        m.mob_mut().no_action_time += 2;
    }
    mob::mob_ai_step(m, level);
}

/// `Monster.tick`: the mob's, and gone on peaceful.
pub fn monster_tick(m: &mut dyn Monster, level: &mut Level) {
    mob::mob_tick(m, level);
    if !level.is_online && level.difficulty == 0 {
        m.remove(level);
    }
}

/// `Monster.findAttackTarget`: the nearest player within 16 blocks, if it can see it.
pub fn monster_find_attack_target(m: &mut dyn PathfinderMob, level: &mut Level) -> Option<EntityId> {
    let player = level.get_nearest_player(m.base(), 16.0)?;
    mob_can_see_id(m, level, player).then_some(player)
}

/// `Monster.hurt`: the mob's, and what hurt it becomes its target, unless it rides or carries it, or is itself.
pub fn monster_hurt(m: &mut dyn Monster, level: &mut Level, source: Source<'_>, dmg: i32) -> bool {
    let me = m.base().id;
    let source_id = source.id(me);
    if !mob::mob_hurt(m, level, source, dmg) {
        return false;
    }
    // Java compared references, so a null source equals a missing rider and riding.
    let b = m.base();
    if b.rider != source_id && b.riding != source_id && source_id != Some(me) {
        m.pathfinder_mut().attack_target = source_id;
    }
    true
}

/// `Monster.checkHurtTarget`: hits a target within 2 blocks whose box overlaps its own in height, every 20 ticks.
pub fn monster_check_hurt_target(m: &mut dyn PathfinderMob, level: &mut Level, target: EntityId, distance: f32) {
    let Some(t) = level.entities.get(target) else { return };
    let (y0, y1) = (m.base().bb.y0, m.base().bb.y1);
    if m.mob().attack_time <= 0 && distance < 2.0 && t.base().bb.y1 > y0 && t.base().bb.y0 < y1 {
        m.mob_mut().attack_time = 20;
        let dmg = m.as_monster_mut().map_or(2, |m| m.monster().attack_damage);
        level.with_entity(target, |t, level| t.hurt(level, Source::Entity(m.as_entity_mut()), dmg));
    }
}

/// `Monster.getWalkTargetValue`: darker is better.
pub fn monster_get_walk_target_value(level: &Level, x: i32, y: i32, z: i32) -> f32 {
    0.5 - level.get_brightness(x, y, z)
}

/// `Monster.canSpawn`: dark enough in sky light and in light overall (darker still in a thunderstorm), then as a
/// pathfinding mob.
pub fn monster_can_spawn(m: &mut dyn Monster, level: &mut Level) -> bool {
    let b = m.base();
    let xt = mth::floor_f64(b.x);
    let yt = mth::floor_f64(b.bb.y0);
    let zt = mth::floor_f64(b.z);
    if level.get_brightness_layer(LightLayer::Sky, xt, yt, zt) > m.base_mut().random.next_int_bounded(32) {
        return false;
    }
    let mut br = level.get_raw_brightness(xt, yt, zt);
    if level.is_thundering() {
        let tmp = level.sky_darken;
        level.sky_darken = 10;
        br = level.get_raw_brightness(xt, yt, zt);
        level.sky_darken = tmp;
    }
    br <= m.base_mut().random.next_int_bounded(8) && pathfinder_mob::pathfinder_mob_can_spawn(m, level)
}

/// `Zombie.aiStep` and `Skeleton.aiStep`'s sunburn: in daylight under the open sky, it may catch fire.
pub fn burn_in_daylight(m: &mut dyn Monster, level: &Level) {
    if level.is_day() {
        let br = entity_get_brightness(m.base(), level);
        let b = m.base_mut();
        if br > 0.5
            && level.can_see_sky(mth::floor_f64(b.x), mth::floor_f64(b.y), mth::floor_f64(b.z))
            && b.random.next_float() * 30.0 < (br - 0.4) * 2.0
        {
            b.on_fire = 300;
        }
    }
}

/// `new Monster(level)` itself: b1.7.3 can make one by its save id ("Monster", 49). It looks like a player.
#[derive(Clone, Debug)]
pub struct PlainMonster {
    pub monster: MonsterBase,
}

crate::entity_deref!(PlainMonster, monster, MonsterBase);

impl PlainMonster {
    pub fn new(level: &Level) -> Self {
        PlainMonster { monster: MonsterBase::new(EntityBase::new(level.next_entity_id())) }
    }
}

impl Entity for PlainMonster {
    crate::entity_common!(crate::entity::EntityKind::Monster);
    crate::entity_as_monster!();
}

impl crate::entity::Mob for PlainMonster {
    crate::mob_common!();
}

impl PathfinderMob for PlainMonster {
    crate::pathfinder_mob_common!();
}

impl Monster for PlainMonster {
    crate::monster_common!();
}
