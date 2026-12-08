//! `client.renderer.entity.SquidRenderer`'s overrides of [`MobRenderer`](super::mob::MobRenderer): a squid turns about
//! its middle, and its tentacles' sweep is its own animation.

use super::EntityContext;
use pc_world::entity::Entity;
use pc_world::entity::animal::Squid;

/// `setupRotations`: turned about a point half a block up, then lowered into place.
pub(crate) fn setup_rotations(c: &mut EntityContext<'_>, e: &dyn Entity, body_rot: f32, a: f32) {
    let Some(mob) = e.downcast_ref::<Squid>() else { return };
    let body_x_rot = mob.x_body_rot_o + (mob.x_body_rot - mob.x_body_rot_o) * a;
    let body_z_rot = mob.z_body_rot_o + (mob.z_body_rot - mob.z_body_rot_o) * a;
    c.rs.translate(0.0, 0.5, 0.0);
    c.rs.rotate(180.0 - body_rot, 0.0, 1.0, 0.0);
    c.rs.rotate(body_x_rot, 1.0, 0.0, 0.0);
    c.rs.rotate(body_z_rot, 0.0, 1.0, 0.0);
    c.rs.translate(0.0, -1.2, 0.0);
}

/// `getBob`.
pub(crate) fn get_bob(e: &dyn Entity, a: f32) -> f32 {
    let Some(mob) = e.downcast_ref::<Squid>() else { return 0.0 };
    mob.old_tentacle_angle + (mob.tentacle_angle - mob.old_tentacle_angle) * a
}
