use super::Vec3;
use crate::EntityId;

/// `world.phys.HitResult`: what a ray hit. Java's `type` field plus nullable members become an enum.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum HitResult {
    /// A block face. `face` is a facing number (crate::direction); `pos` is where the ray met it.
    Tile { x: i32, y: i32, z: i32, face: i32, pos: Vec3 },
    /// An entity; `pos` is the entity's position when it was hit, as in Java.
    Entity { entity: EntityId, pos: Vec3 },
}

impl HitResult {
    pub fn pos(&self) -> Vec3 {
        match *self {
            HitResult::Tile { pos, .. } | HitResult::Entity { pos, .. } => pos,
        }
    }
}
