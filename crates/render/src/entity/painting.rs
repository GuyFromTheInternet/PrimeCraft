//! `client.renderer.entity.PaintingRenderer`: a painting, in 16 by 16 pixel pieces each lit by the block it is in:
//! the fronts with the motive's own image, then the backs and edges with the back's.

use super::EntityContext;
use pc_core::mth;
use pc_world::entity::Entity;
use pc_world::entity::painting::{Motive, Painting};

/// `render`.
pub fn render(c: &mut EntityContext<'_>, e: &dyn Entity, x: f64, y: f64, z: f64, rot: f32) {
    let Some(painting) = e.downcast_ref::<Painting>() else { return };
    let Some(motive) = painting.motive else { return };
    c.rs.push_matrix();
    c.rs.translate(x as f32, y as f32, z as f32);
    c.rs.rotate(rot, 0.0, 1.0, 0.0);
    let s = 0.0625f32;
    c.rs.scale(s, s, s);
    render_painting(c, painting, &motive);
    c.rs.pop_matrix();
}

/// `renderPainting`.
fn render_painting(c: &mut EntityContext<'_>, painting: &Painting, motive: &Motive) {
    let w = motive.w;
    let h = motive.h;
    let xx0 = -w as f32 / 2.0;
    let yy0 = -h as f32 / 2.0;
    let z0 = -0.5f32 as f64;
    let z1 = 0.5f32 as f64;
    c.bind_texture(&format!("/textures/painting/{}.png", motive.texture_name));
    for xs in 0..w / 16 {
        for ys in 0..h / 16 {
            let x0 = xx0 + ((xs + 1) * 16) as f32;
            let x1 = xx0 + (xs * 16) as f32;
            let y0 = yy0 + ((ys + 1) * 16) as f32;
            let y1 = yy0 + (ys * 16) as f32;
            set_brightness(c, painting, (x0 + x1) / 2.0, (y0 + y1) / 2.0);
            let fu0 = (w - xs * 16) as f32 / w as f32;
            let fu1 = (w - (xs + 1) * 16) as f32 / w as f32;
            let fv0 = (h - ys * 16) as f32 / h as f32;
            let fv1 = (h - (ys + 1) * 16) as f32 / h as f32;
            let (x0, x1, y0, y1) = (x0 as f64, x1 as f64, y0 as f64, y1 as f64);
            let (fu0, fu1, fv0, fv1) = (fu0 as f64, fu1 as f64, fv0 as f64, fv1 as f64);
            let t = &mut *c.t;
            t.begin();
            t.normal(0.0, 0.0, -1.0);
            t.vertex_uv(x0, y1, z0, fu1, fv0);
            t.vertex_uv(x1, y1, z0, fu0, fv0);
            t.vertex_uv(x1, y0, z0, fu0, fv1);
            t.vertex_uv(x0, y0, z0, fu1, fv1);
            t.end(c.rs);
        }
    }
    c.bind_texture("/textures/painting/back.png");
    // The back shows the whole back texture; the top and bottom edges show its first row of pixels and the sides its
    // first column. They sample just inside its border, so this holds at any resolution.
    let edge = 1.0e-4f32 as f64;
    for xs in 0..w / 16 {
        for ys in 0..h / 16 {
            let x0 = xx0 + ((xs + 1) * 16) as f32;
            let x1 = xx0 + (xs * 16) as f32;
            let y0 = yy0 + ((ys + 1) * 16) as f32;
            let y1 = yy0 + (ys * 16) as f32;
            set_brightness(c, painting, (x0 + x1) / 2.0, (y0 + y1) / 2.0);
            let (x0, x1, y0, y1) = (x0 as f64, x1 as f64, y0 as f64, y1 as f64);
            let t = &mut *c.t;
            t.begin();
            t.normal(0.0, 0.0, 1.0);
            t.vertex_uv(x0, y0, z1, 0.0, 0.0);
            t.vertex_uv(x1, y0, z1, 1.0, 0.0);
            t.vertex_uv(x1, y1, z1, 1.0, 1.0);
            t.vertex_uv(x0, y1, z1, 0.0, 1.0);
            t.normal(0.0, -1.0, 0.0);
            t.vertex_uv(x0, y0, z0, 0.0, edge);
            t.vertex_uv(x1, y0, z0, 1.0, edge);
            t.vertex_uv(x1, y0, z1, 1.0, edge);
            t.vertex_uv(x0, y0, z1, 0.0, edge);
            t.normal(0.0, 1.0, 0.0);
            t.vertex_uv(x0, y1, z1, 0.0, edge);
            t.vertex_uv(x1, y1, z1, 1.0, edge);
            t.vertex_uv(x1, y1, z0, 1.0, edge);
            t.vertex_uv(x0, y1, z0, 0.0, edge);
            t.normal(-1.0, 0.0, 0.0);
            t.vertex_uv(x0, y0, z1, edge, 0.0);
            t.vertex_uv(x0, y1, z1, edge, 1.0);
            t.vertex_uv(x0, y1, z0, edge, 1.0);
            t.vertex_uv(x0, y0, z0, edge, 0.0);
            t.normal(1.0, 0.0, 0.0);
            t.vertex_uv(x1, y0, z0, edge, 0.0);
            t.vertex_uv(x1, y1, z0, edge, 1.0);
            t.vertex_uv(x1, y1, z1, edge, 1.0);
            t.vertex_uv(x1, y0, z1, edge, 0.0);
            t.end(c.rs);
        }
    }
}

/// `setBrightness`: the light of the block a piece of the painting is in.
fn set_brightness(c: &mut EntityContext<'_>, painting: &Painting, ss: f32, ya: f32) {
    let b = &painting.entity;
    let mut x = mth::floor_f64(b.x);
    let y = mth::floor_f64(b.y + (ya / 16.0) as f64);
    let mut z = mth::floor_f64(b.z);
    if painting.dir == 0 {
        x = mth::floor_f64(b.x + (ss / 16.0) as f64);
    }
    if painting.dir == 1 {
        z = mth::floor_f64(b.z - (ss / 16.0) as f64);
    }
    if painting.dir == 2 {
        x = mth::floor_f64(b.x - (ss / 16.0) as f64);
    }
    if painting.dir == 3 {
        z = mth::floor_f64(b.z + (ss / 16.0) as f64);
    }
    use pc_world::level::LevelSource;
    let light = c.level.get_light_color(x, y, z, 0);
    c.rs.set_light(light);
    c.rs.color3(1.0, 1.0, 1.0);
}
