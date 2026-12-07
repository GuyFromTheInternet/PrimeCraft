//! `world.entity.MobCategory`: the three kinds of mob the spawner keeps topped up, with their caps and where they
//! spawn.

use crate::entity::{EntityClass, EntityKind};
use crate::material::{self, Material};

/// See the module docs.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum MobCategory {
    /// `monster`: `Enemy`s, up to 70, in air.
    Monster,
    /// `creature`: `Animal`s, up to 15, in air.
    Creature,
    /// `waterCreature`: `WaterAnimal`s, up to 5, in water.
    WaterCreature,
}

impl MobCategory {
    /// `values()`, in Java's order.
    pub const VALUES: [MobCategory; 3] = [MobCategory::Monster, MobCategory::Creature, MobCategory::WaterCreature];

    /// `getBaseClass`.
    pub const fn get_base_class(self) -> EntityClass {
        match self {
            MobCategory::Monster => EntityClass::Enemy,
            MobCategory::Creature => EntityClass::Animal,
            MobCategory::WaterCreature => EntityClass::WaterAnimal,
        }
    }

    /// Whether an entity of this kind counts in the category.
    pub const fn contains(self, kind: EntityKind) -> bool {
        self.get_base_class().matches(kind)
    }

    /// `getMaxInstancesPerChunk`.
    pub const fn get_max_instances_per_chunk(self) -> i32 {
        match self {
            MobCategory::Monster => 70,
            MobCategory::Creature => 15,
            MobCategory::WaterCreature => 5,
        }
    }

    /// `getSpawnPositionMaterial`.
    pub fn get_spawn_position_material(self) -> &'static Material {
        match self {
            MobCategory::Monster | MobCategory::Creature => &material::AIR,
            MobCategory::WaterCreature => &material::WATER,
        }
    }

    /// `isFriendly`.
    pub const fn is_friendly(self) -> bool {
        !matches!(self, MobCategory::Monster)
    }
}

impl crate::biome::Biome {
    /// `getMobs(category)`: the mobs a biome spawns of a category, with their weights. Their save ids name the
    /// entities, made through [`crate::entity::entity_io::new_entity`].
    pub fn get_mobs(&self, category: MobCategory) -> &'static [crate::biome::MobSpawnerData] {
        match category {
            MobCategory::Monster => self.enemies(),
            MobCategory::Creature => self.friendlies(),
            MobCategory::WaterCreature => self.water_friendlies(),
        }
    }
}
