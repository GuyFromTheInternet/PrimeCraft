//! `world.entity.animal.Animal` and `WaterAnimal`: pathfinding mobs with no fields of their own. Land animals like
//! grass and spawn on it in the light; water animals spawn anywhere unobstructed. Which class a mob is comes from
//! [`crate::entity::EntityKind::is_animal`] and `is_water_animal`, and [`crate::entity::Mob`]'s provided methods use
//! these functions for them.

use crate::entity::EntityBase;
use crate::entity::mob::MobBase;
use crate::entity::pathfinder_mob::{self, PathfinderMob, PathfinderMobBase};
use crate::ids::block as tile;
use crate::level::{Level, LevelSource};
use pc_core::mth;

/// `new Animal(level)` (and `WaterAnimal`) after `Entity`'s constructor.
pub fn animal_base(entity: EntityBase) -> PathfinderMobBase {
    PathfinderMobBase::new(MobBase::new(entity))
}

/// `Animal.getWalkTargetValue`: grass most of all, else the light.
pub fn animal_get_walk_target_value(level: &Level, x: i32, y: i32, z: i32) -> f32 {
    if level.get_tile(x, y - 1, z) == tile::GRASS { 10.0 } else { level.get_brightness(x, y, z) - 0.5 }
}

/// `Animal.canSpawn`: on grass, in light above 8, and as a pathfinding mob.
pub fn animal_can_spawn(p: &mut dyn PathfinderMob, level: &mut Level) -> bool {
    let b = p.base();
    let xt = mth::floor_f64(b.x);
    let yt = mth::floor_f64(b.bb.y0);
    let zt = mth::floor_f64(b.z);
    level.get_tile(xt, yt - 1, zt) == tile::GRASS
        && level.get_undarkened_raw_brightness(xt, yt, zt) > 8
        && pathfinder_mob::pathfinder_mob_can_spawn(p, level)
}
