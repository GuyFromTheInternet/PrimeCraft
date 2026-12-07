//! What every entity renderer shares (Java: `client.renderer.entity.EntityRenderer`): the fire round a burning entity,
//! and an outlined box for entities with no look of their own.

use super::{EntityContext, icon_rect};
use crate::textures::AtlasKind;
use pc_core::Aabb;
use pc_world::block::Icon;
use pc_world::block::fire::FireBlock;
use pc_world::entity::Entity;
use pc_world::light::light_color;

/// `postRender`: what goes round an entity once it is drawn: the fire round it, if it burns. Not in the sun's shadow
/// pass: the fire casts no shadow.
pub fn post_render(c: &mut EntityContext<'_>, e: &dyn Entity, x: f64, y: f64, z: f64) {
    if e.base().is_on_fire() {
        render_flame(c, e, x, y, z);
    }
}

/// `renderFlame`: the two layers of fire, in rising sheets that face the camera, each narrower than the last.
pub fn render_flame(c: &mut EntityContext<'_>, e: &dyn Entity, x: f64, y: f64, z: f64) {
    let b = e.base();
    c.rs.disable_lighting();
    // Fire shines by itself.
    c.rs.set_light(light_color::glowing(light_color::FULL_BRIGHT, 15));
    let layer0 = icon_rect(c.textures, AtlasKind::Blocks, Icon::new(FireBlock::LAYERS[0]));
    let layer1 = icon_rect(c.textures, AtlasKind::Blocks, Icon::new(FireBlock::LAYERS[1]));
    c.rs.push_matrix();
    c.rs.translate(x as f32, y as f32, z as f32);
    let s = b.bb_width * 1.4;
    c.rs.scale(s, s, s);
    c.bind_block_atlas();
    let t = &mut *c.t;
    let mut r = 0.5f32;
    let xo = 0.0f32;
    let mut h = b.bb_height / s;
    let mut yo = (b.y - b.bb.y0) as f32;
    c.rs.rotate(-c.camera.player_rot_y, 0.0, 1.0, 0.0);
    c.rs.translate(0.0, 0.0, -0.3 + (h as i32) as f32 * 0.02);
    c.rs.color(1.0, 1.0, 1.0, 1.0);
    let mut zo = 0.0f32;
    let mut ss = 0;
    t.begin();
    while h > 0.0 {
        let layer = if ss % 2 == 0 { layer0 } else { layer1 };
        let mut u0 = layer.get_u(0.0);
        let mut u1 = layer.get_u(15.99f32 as f64);
        let v0 = layer.get_v(0.0);
        let v1 = layer.get_v(15.99f32 as f64);
        if ss / 2 % 2 == 0 {
            std::mem::swap(&mut u0, &mut u1);
        }
        t.vertex_uv((r - xo) as f64, (0.0 - yo) as f64, zo as f64, u1 as f64, v1 as f64);
        t.vertex_uv((-r - xo) as f64, (0.0 - yo) as f64, zo as f64, u0 as f64, v1 as f64);
        t.vertex_uv((-r - xo) as f64, (1.4 - yo) as f64, zo as f64, u0 as f64, v0 as f64);
        t.vertex_uv((r - xo) as f64, (1.4 - yo) as f64, zo as f64, u1 as f64, v0 as f64);
        h -= 0.45;
        yo -= 0.45;
        r *= 0.9;
        zo += 0.03;
        ss += 1;
    }
    t.end(c.rs);
    c.rs.pop_matrix();
    c.rs.enable_lighting();
}

/// `render(AABB, xo, yo, zo)`: a white box, untextured, with its faces' normals.
pub fn render_aabb(c: &mut EntityContext<'_>, bb: &Aabb, xo: f64, yo: f64, zo: f64) {
    c.rs.disable_texture();
    let t = &mut *c.t;
    c.rs.color(1.0, 1.0, 1.0, 1.0);
    t.begin();
    t.offset(xo, yo, zo);
    t.normal(0.0, 0.0, -1.0);
    t.vertex(bb.x0, bb.y1, bb.z0);
    t.vertex(bb.x1, bb.y1, bb.z0);
    t.vertex(bb.x1, bb.y0, bb.z0);
    t.vertex(bb.x0, bb.y0, bb.z0);
    t.normal(0.0, 0.0, 1.0);
    t.vertex(bb.x0, bb.y0, bb.z1);
    t.vertex(bb.x1, bb.y0, bb.z1);
    t.vertex(bb.x1, bb.y1, bb.z1);
    t.vertex(bb.x0, bb.y1, bb.z1);
    t.normal(0.0, -1.0, 0.0);
    t.vertex(bb.x0, bb.y0, bb.z0);
    t.vertex(bb.x1, bb.y0, bb.z0);
    t.vertex(bb.x1, bb.y0, bb.z1);
    t.vertex(bb.x0, bb.y0, bb.z1);
    t.normal(0.0, 1.0, 0.0);
    t.vertex(bb.x0, bb.y1, bb.z1);
    t.vertex(bb.x1, bb.y1, bb.z1);
    t.vertex(bb.x1, bb.y1, bb.z0);
    t.vertex(bb.x0, bb.y1, bb.z0);
    t.normal(-1.0, 0.0, 0.0);
    t.vertex(bb.x0, bb.y0, bb.z1);
    t.vertex(bb.x0, bb.y1, bb.z1);
    t.vertex(bb.x0, bb.y1, bb.z0);
    t.vertex(bb.x0, bb.y0, bb.z0);
    t.normal(1.0, 0.0, 0.0);
    t.vertex(bb.x1, bb.y0, bb.z0);
    t.vertex(bb.x1, bb.y1, bb.z0);
    t.vertex(bb.x1, bb.y1, bb.z1);
    t.vertex(bb.x1, bb.y0, bb.z1);
    t.offset(0.0, 0.0, 0.0);
    t.end(c.rs);
    c.rs.enable_texture();
}

/// `renderFlat(AABB)`: the box's faces with no normals, in whatever state is set.
pub fn render_flat(c: &mut EntityContext<'_>, bb: &Aabb) {
    let t = &mut *c.t;
    t.begin();
    t.vertex(bb.x0, bb.y1, bb.z0);
    t.vertex(bb.x1, bb.y1, bb.z0);
    t.vertex(bb.x1, bb.y0, bb.z0);
    t.vertex(bb.x0, bb.y0, bb.z0);
    t.vertex(bb.x0, bb.y0, bb.z1);
    t.vertex(bb.x1, bb.y0, bb.z1);
    t.vertex(bb.x1, bb.y1, bb.z1);
    t.vertex(bb.x0, bb.y1, bb.z1);
    t.vertex(bb.x0, bb.y0, bb.z0);
    t.vertex(bb.x1, bb.y0, bb.z0);
    t.vertex(bb.x1, bb.y0, bb.z1);
    t.vertex(bb.x0, bb.y0, bb.z1);
    t.vertex(bb.x0, bb.y1, bb.z1);
    t.vertex(bb.x1, bb.y1, bb.z1);
    t.vertex(bb.x1, bb.y1, bb.z0);
    t.vertex(bb.x0, bb.y1, bb.z0);
    t.vertex(bb.x0, bb.y0, bb.z1);
    t.vertex(bb.x0, bb.y1, bb.z1);
    t.vertex(bb.x0, bb.y1, bb.z0);
    t.vertex(bb.x0, bb.y0, bb.z0);
    t.vertex(bb.x1, bb.y0, bb.z0);
    t.vertex(bb.x1, bb.y1, bb.z0);
    t.vertex(bb.x1, bb.y1, bb.z1);
    t.vertex(bb.x1, bb.y0, bb.z1);
    t.end(c.rs);
}
