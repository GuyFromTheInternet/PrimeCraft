//! `client.renderer.entity.DefaultRenderer`: an entity with no renderer of its own is drawn as its box, in white.

use super::EntityContext;
use super::entity::render_aabb;
use pc_world::entity::Entity;

/// `render`.
pub fn render(c: &mut EntityContext<'_>, e: &dyn Entity, x: f64, y: f64, z: f64) {
    let b = e.base();
    c.rs.push_matrix();
    render_aabb(c, &b.bb, x - b.x_old, y - b.y_old, z - b.z_old);
    c.rs.pop_matrix();
}
