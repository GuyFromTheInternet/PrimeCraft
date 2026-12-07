//! `client.renderer.entity.ChickenRenderer`'s override of [`MobRenderer`](super::mob::MobRenderer): the flapping of the
//! wings is the chicken's own animation.

use pc_core::mth;
use pc_world::entity::Entity;
use pc_world::entity::animal::Chicken;

/// `getBob`.
pub(crate) fn get_bob(e: &dyn Entity, a: f32) -> f32 {
    let Some(mob) = e.downcast_ref::<Chicken>() else { return 0.0 };
    let flap = mob.o_flap + (mob.flap - mob.o_flap) * a;
    let flap_speed = mob.o_flap_speed + (mob.flap_speed - mob.o_flap_speed) * a;
    (mth::sin(flap) + 1.0) * flap_speed
}
