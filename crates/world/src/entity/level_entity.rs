//! `world.entity.LevelEntity`: the base of entities the level keeps outside its chunks, the "global" entities. Only
//! [`crate::entity::lightning::Lightning`] is one; [`EntityKind::is_level_entity`] tells them apart.

use crate::entity::EntityKind;

impl EntityKind {
    /// `instanceof LevelEntity`.
    pub const fn is_level_entity(self) -> bool {
        matches!(self, EntityKind::Lightning)
    }
}
