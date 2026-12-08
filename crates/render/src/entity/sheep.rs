//! `client.renderer.entity.SheepRenderer`'s overrides of [`MobRenderer`](super::mob::MobRenderer): an unshorn sheep's
//! wool, dyed its colour.

use super::{EntityContext, world_light};
use pc_world::entity::Entity;
use pc_world::entity::animal::Sheep;
use pc_world::entity::animal::sheep::COLOR;

/// `prepareArmor`: the wool on layer 0, unless it is shorn.
pub(crate) fn prepare_armor(c: &mut EntityContext<'_>, e: &dyn Entity, layer: i32) -> bool {
    let Some(sheep) = e.downcast_ref::<Sheep>() else { return false };
    if layer == 0 && !sheep.is_sheared() {
        c.bind_texture("/mob/sheep_fur.png");
        world_light::for_entity(c.rs, e, c.level);
        let color = sheep.get_color() as usize;
        c.rs.color3(COLOR[color][0], COLOR[color][1], COLOR[color][2]);
        true
    } else {
        false
    }
}
