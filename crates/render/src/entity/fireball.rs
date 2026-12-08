//! `client.renderer.entity.FireballRenderer`: a ghast's fireball, drawn as the snowball's icon twice the size (as
//! b1.7.3 drew it), facing the camera.

use super::item_sprite::billboard;
use super::{EntityContext, icon_rect};
use crate::textures::AtlasKind;
use pc_world::ids::item as item_ids;
use pc_world::item::registry::items;

/// `render`.
pub fn render(c: &mut EntityContext<'_>, x: f64, y: f64, z: f64) {
    c.rs.push_matrix();
    c.rs.translate(x as f32, y as f32, z as f32);
    let s = 2.0f32;
    c.rs.scale(s / 1.0, s / 1.0, s / 1.0);
    let icon = items().item(item_ids::SNOW_BALL).get_icon(0);
    c.bind_item_atlas();
    let icon = icon_rect(c.textures, AtlasKind::Items, icon);
    billboard(c, icon.u0, icon.u1, icon.v0, icon.v1, 0.25);
    c.rs.pop_matrix();
}
