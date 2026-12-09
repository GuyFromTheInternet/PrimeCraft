//! A free camera (Java: `HarnessCamera`): the frame is drawn from this mob when it is the camera, so the view can be
//! placed anywhere at any angle while the player stays where it is (and is drawn like any other entity). It is never
//! added to a level, so nothing ticks, collides with or targets it. Its y is the eye height itself.

use pc_core::EntityId;
use pc_world::entity::{Entity, EntityBase, EntityKind, Mob, MobBase};
use pc_world::level::Level;

/// The free camera's entity id: below every id the server gives (they count up from 0).
const CAMERA_ID: EntityId = EntityId(i32::MIN);

pub struct HarnessCamera {
    mob: MobBase,
}

pc_world::entity_deref!(HarnessCamera, mob, MobBase);

impl HarnessCamera {
    /// `new HarnessCamera(level)`: at the eye height above its place, with full health and no physics. Java gave it
    /// the next id of the one entity counter every entity shared. Here the server numbers the entities the client
    /// sees, and the client level's own counter can give an id the server later gives an entity too; the frame leaves
    /// out the entity with the camera's id, so that one would not be drawn. The camera takes an id the server never
    /// gives instead.
    pub fn new() -> Self {
        let mut mob = MobBase::new(EntityBase::new(CAMERA_ID));
        mob.height_offset = 1.62;
        mob.health = 20;
        mob.no_physics = true;
        HarnessCamera { mob }
    }

    /// Places the eye at (x, y, z) looking along yaw and pitch (degrees, as for the player), with no motion blur.
    pub fn place(&mut self, x: f64, y: f64, z: f64, yaw: f32, pitch: f32) {
        let m = &mut self.mob;
        (m.xo, m.x_old, m.x) = (x, x, x);
        (m.yo, m.y_old, m.y) = (y, y, y);
        (m.zo, m.z_old, m.z) = (z, z, z);
        (m.y_rot_o, m.y_rot) = (yaw, yaw);
        (m.x_rot_o, m.x_rot) = (pitch, pitch);
        (m.y_body_rot_o, m.y_body_rot) = (yaw, yaw);
        m.set_pos(x, y, z);
    }
}

impl Default for HarnessCamera {
    fn default() -> Self {
        Self::new()
    }
}

impl Entity for HarnessCamera {
    pc_world::entity_common!(EntityKind::Other);
    pc_world::entity_as_mob!();

    fn get_head_height(&self) -> f32 {
        0.0
    }

    fn tick(&mut self, _level: &mut Level) {}

    fn is_pickable(&self) -> bool {
        false
    }

    fn is_pushable(&self) -> bool {
        false
    }
}

impl Mob for HarnessCamera {
    pc_world::mob_common!();
}
