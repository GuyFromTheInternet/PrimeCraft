//! `client.renderer.entity.PigRenderer`'s override of [`MobRenderer`](super::mob::MobRenderer): a saddled pig's saddle.

use super::EntityContext;
use pc_world::entity::Entity;
use pc_world::entity::animal::Pig;

/// `prepareArmor`: the saddle on layer 0. Java bound the saddle's texture for every layer, saddled or not.
pub(crate) fn prepare_armor(c: &mut EntityContext<'_>, e: &dyn Entity, layer: i32) -> bool {
    c.bind_texture("/mob/saddle.png");
    layer == 0 && e.downcast_ref::<Pig>().is_some_and(|p| p.has_saddle())
}
