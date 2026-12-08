//! `client.renderer.entity.ItemSpriteRenderer`: a thrown snowball or egg, drawn as its item's icon facing the camera.

use super::{EntityContext, item_icon_rect};
use pc_world::item::Item;

/// `render` for an entity drawn as `item`'s icon, half a block across.
pub fn render(c: &mut EntityContext<'_>, item: &dyn Item, x: f64, y: f64, z: f64) {
    c.rs.push_matrix();
    c.rs.translate(x as f32, y as f32, z as f32);
    c.rs.scale(0.5, 0.5, 0.5);
    c.bind_icon_atlas(item.has_block_icon());
    let icon = item_icon_rect(c.textures, item.get_icon(0), item.has_block_icon());
    billboard(c, icon.u0, icon.u1, icon.v0, icon.v1, 0.25);
    c.rs.pop_matrix();
}

/// A unit square of an icon turned to face the camera, its bottom `yo` below the entity's place: what the sprite
/// renderers share.
pub(crate) fn billboard(c: &mut EntityContext<'_>, u0: f32, u1: f32, v0: f32, v1: f32, yo: f32) {
    let r = 1.0f32;
    let xo = 0.5f32;
    c.rs.rotate(180.0 - c.camera.player_rot_y, 0.0, 1.0, 0.0);
    c.rs.rotate(-c.camera.player_rot_x, 1.0, 0.0, 0.0);
    let t = &mut *c.t;
    let (u0, u1, v0, v1) = (u0 as f64, u1 as f64, v0 as f64, v1 as f64);
    t.begin();
    t.normal(0.0, 1.0, 0.0);
    t.vertex_uv((0.0 - xo) as f64, (0.0 - yo) as f64, 0.0, u0, v1);
    t.vertex_uv((r - xo) as f64, (0.0 - yo) as f64, 0.0, u1, v1);
    t.vertex_uv((r - xo) as f64, (1.0 - yo) as f64, 0.0, u1, v0);
    t.vertex_uv((0.0 - xo) as f64, (1.0 - yo) as f64, 0.0, u0, v0);
    t.end(c.rs);
}
