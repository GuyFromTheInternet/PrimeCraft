//! `client.renderer.entity.TntRenderer`: primed TNT, swelling in its last half second and flashing white every half
//! second until it goes off.

use super::{EntityContext, world_light};
use pc_world::block::blocks;
use pc_world::entity::Entity;
use pc_world::entity::item::PrimedTnt;
use pc_world::ids::block as ids;

/// `render`.
pub fn render(c: &mut EntityContext<'_>, e: &dyn Entity, x: f64, y: f64, z: f64, a: f32) {
    let Some(tnt) = e.downcast_ref::<PrimedTnt>() else { return };
    c.rs.push_matrix();
    c.rs.translate(x as f32, y as f32, z as f32);
    if (tnt.life as f32 - a + 1.0) < 10.0 {
        let mut g = 1.0 - (tnt.life as f32 - a + 1.0) / 10.0;
        if g < 0.0 {
            g = 0.0;
        }
        if g > 1.0 {
            g = 1.0;
        }
        g *= g;
        g *= g;
        let s = 1.0 + g * 0.3;
        c.rs.scale(s, s, s);
    }
    let br = (1.0 - (tnt.life as f32 - a + 1.0) / 100.0) * 0.8;
    c.bind_block_atlas();
    world_light::for_entity(c.rs, e, c.level);
    let block = blocks().block(ids::TNT);
    c.render_tile(block, 0);
    let flash = tnt.get_flash(a);
    if flash > 0.0 {
        // White for a moment every half second, coming on and going off quickly (PrimedTnt.getFlash).
        c.rs.disable_texture();
        c.rs.disable_lighting();
        c.rs.enable_blend();
        c.rs.blend_func_gl(770, 772);
        c.rs.color(1.0, 1.0, 1.0, br * flash);
        // The flash shines by itself, whatever the light.
        let lit = world_light::suspend(c.rs);
        c.render_tile(block, 0);
        world_light::resume(c.rs, lit);
        c.rs.color(1.0, 1.0, 1.0, 1.0);
        c.rs.disable_blend();
        c.rs.enable_lighting();
        c.rs.enable_texture();
    }
    c.rs.pop_matrix();
}
