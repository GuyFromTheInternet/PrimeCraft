//! `client.renderer.entity.ArrowRenderer`: an arrow, its shaft four crossed quads and its tail feathers two, quivering
//! a moment after it sticks.

use super::EntityContext;
use pc_core::mth;
use pc_world::entity::Entity;
use pc_world::entity::projectile::Arrow;

/// `render`. An arrow that has never turned is not drawn: it has only just been made.
pub fn render(c: &mut EntityContext<'_>, e: &dyn Entity, x: f64, y: f64, z: f64, a: f32) {
    let Some(arrow) = e.downcast_ref::<Arrow>() else { return };
    let b = e.base();
    if b.y_rot_o == 0.0 && b.x_rot_o == 0.0 {
        return;
    }
    c.bind_texture("/item/arrows.png");
    c.rs.push_matrix();
    c.rs.translate(x as f32, y as f32, z as f32);
    c.rs.rotate(b.y_rot_o + (b.y_rot - b.y_rot_o) * a - 90.0, 0.0, 1.0, 0.0);
    c.rs.rotate(b.x_rot_o + (b.x_rot - b.x_rot_o) * a, 0.0, 0.0, 1.0);
    let ty = 0;
    let u0 = 0.0f32;
    let u1 = 0.5f32;
    let v0 = (ty * 10) as f32 / 32.0;
    let v1 = (5 + ty * 10) as f32 / 32.0;
    let u02 = 0.0f32;
    let u12 = 0.15625f32;
    let v02 = (5 + ty * 10) as f32 / 32.0;
    let v12 = (10 + ty * 10) as f32 / 32.0;
    let ss = 0.05625f32;
    let shake = arrow.shake_time as f32 - a;
    if shake > 0.0 {
        let pow = -mth::sin(shake * 3.0) * shake;
        c.rs.rotate(pow, 0.0, 0.0, 1.0);
    }
    c.rs.rotate(45.0, 1.0, 0.0, 0.0);
    c.rs.scale(ss, ss, ss);
    c.rs.translate(-4.0, 0.0, 0.0);
    let (u0, u1, v0, v1) = (u0 as f64, u1 as f64, v0 as f64, v1 as f64);
    let (u02, u12, v02, v12) = (u02 as f64, u12 as f64, v02 as f64, v12 as f64);
    c.rs.normal(ss, 0.0, 0.0);
    c.t.begin();
    c.t.vertex_uv(-7.0, -2.0, -2.0, u02, v02);
    c.t.vertex_uv(-7.0, -2.0, 2.0, u12, v02);
    c.t.vertex_uv(-7.0, 2.0, 2.0, u12, v12);
    c.t.vertex_uv(-7.0, 2.0, -2.0, u02, v12);
    c.t.end(c.rs);
    c.rs.normal(-ss, 0.0, 0.0);
    c.t.begin();
    c.t.vertex_uv(-7.0, 2.0, -2.0, u02, v02);
    c.t.vertex_uv(-7.0, 2.0, 2.0, u12, v02);
    c.t.vertex_uv(-7.0, -2.0, 2.0, u12, v12);
    c.t.vertex_uv(-7.0, -2.0, -2.0, u02, v12);
    c.t.end(c.rs);
    for _ in 0..4 {
        c.rs.rotate(90.0, 1.0, 0.0, 0.0);
        c.rs.normal(0.0, 0.0, ss);
        c.t.begin();
        c.t.vertex_uv(-8.0, -2.0, 0.0, u0, v0);
        c.t.vertex_uv(8.0, -2.0, 0.0, u1, v0);
        c.t.vertex_uv(8.0, 2.0, 0.0, u1, v1);
        c.t.vertex_uv(-8.0, 2.0, 0.0, u0, v1);
        c.t.end(c.rs);
    }
    c.rs.pop_matrix();
}
