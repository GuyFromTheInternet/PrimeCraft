//! The two white lights items and models are shaded by where the world's light does not reach them: in menus, and
//! for the player model in the inventory (Java: `client.Lighting`).
//!
//! The lights are placed by the model-view matrix current when they are turned on, as OpenGL placed its lights, so
//! code that turns them with the matrix first gets the lighting it always had.

use crate::gpu::state::DrawState;

pub fn turn_off(rs: &mut DrawState) {
    rs.disable_lighting();
}

pub fn turn_on(rs: &mut DrawState) {
    rs.enable_lighting();
    rs.set_item_lights(0.2, 1.0, -0.7, -0.2, 1.0, 0.7);
}
