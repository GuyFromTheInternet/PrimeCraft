//! `client.renderer.entity.SpiderRenderer`'s overrides of [`MobRenderer`](super::mob::MobRenderer): a spider falls over
//! all the way as it dies, and its eyes glow, the more the darker it is.

use super::{EntityContext, world_light};
use pc_world::entity::Entity;
use pc_world::entity::entity::entity_get_light_color;
use pc_world::light::light_color;

/// `prepareArmor`: the eyes on layer 0, shining by themselves, blended in the more the darker the light round it.
pub(crate) fn prepare_armor(c: &mut EntityContext<'_>, e: &dyn Entity, layer: i32) -> bool {
    if layer != 0 {
        return false;
    }
    c.bind_texture("/mob/spider_eyes.png");
    let br = (1.0 - world_light::luminance(entity_get_light_color(e.base(), c.level), c.light)) * 0.5;
    c.rs.set_light(light_color::glowing(light_color::FULL_BRIGHT, 15));
    c.rs.enable_blend();
    c.rs.disable_alpha_test();
    c.rs.blend_func_gl(770, 771);
    c.rs.color(1.0, 1.0, 1.0, br);
    true
}
