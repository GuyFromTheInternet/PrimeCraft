//! `client.renderer.entity.WolfRenderer`'s overrides of [`MobRenderer`](super::mob::MobRenderer): the tail's raise is
//! the wolf's own animation; and a wet wolf is darker (which Java's `WolfModel.prepareMobModel` set as it posed the
//! model).

use super::{EntityContext, world_light};
use pc_world::entity::Entity;
use pc_world::entity::animal::Wolf;

/// `getBob`: how high the tail is held.
pub(crate) fn get_bob(e: &dyn Entity) -> f32 {
    e.downcast_ref::<Wolf>().map_or(0.0, |w| w.get_tail_x_rot())
}

/// The end of `WolfModel.prepareMobModel`: a wet wolf is drawn darker, in its own light.
pub(crate) fn after_prepare(c: &mut EntityContext<'_>, e: &dyn Entity, a: f32) {
    let Some(wolf) = e.downcast_ref::<Wolf>() else { return };
    if wolf.is_fur_wet() {
        world_light::for_entity(c.rs, e, c.level);
        let br = wolf.get_wet_brightness(a);
        c.rs.color3(br, br, br);
    }
}
