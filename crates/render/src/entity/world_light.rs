//! The calls the entity, item and block entity renderers make to `WorldLight`'s statics (Java:
//! `client.renderer.WorldLight`). WP16 owns `WorldLight`; these only set and read the render system's light and its
//! switch, as Java's did, so they are here as Java has them. `// WP16:` WP16's `WorldLight` may take them over.

use crate::gpu::DrawState;
use crate::sky::WorldLightColor;
use pc_world::block::blocks;
use pc_world::entity::Entity;
use pc_world::entity::entity::entity_get_light_color;
use pc_world::item::ItemStack;
use pc_world::level::Level;
use pc_world::light::light_color;

/// `forEntity(entity, a)`: the light an entity is drawn in, the light where it is, and its own fire's if it burns.
pub fn for_entity(rs: &mut DrawState, e: &dyn Entity, level: &Level) {
    let mut light = entity_get_light_color(e.base(), level);
    if e.base().is_on_fire() {
        light = light_color::max(light, light_color::pack(0, 15));
    }
    rs.set_light(light);
}

/// `suspend()`: stops lighting by the world's light, for something that shines by itself, and tells whether it was on.
pub fn suspend(rs: &mut DrawState) -> bool {
    let was_on = rs.is_world_lighting();
    if was_on {
        rs.set_world_lighting(false);
    }
    was_on
}

/// `resume(wasOn)`.
pub fn resume(rs: &mut DrawState, was_on: bool) {
    if was_on {
        rs.set_world_lighting(true);
    }
}

/// `forItem(light, item)`: the light an item drawn as a flat sprite is drawn in: shining by itself if it is a block
/// that gives off light.
pub fn for_item(light: i32, item: Option<&ItemStack>) -> i32 {
    match item {
        Some(item) if item.id < 256 && blocks().light_emission[item.id as usize] > 0 => {
            light_color::glowing(light, blocks().light_emission[item.id as usize])
        }
        _ => light,
    }
}

/// `luminance(light)`: how bright a light looks, 0 to 1.
pub fn luminance(light: i32, colors: &dyn WorldLightColor) -> f32 {
    let c = color_of(light, colors);
    (c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11).min(1.0)
}

/// `colorOf(light)`: the colour of a light on something lit from all round, this frame.
pub fn color_of(light: i32, colors: &dyn WorldLightColor) -> [f32; 3] {
    colors.color_at((light >> 16 & 0xFF) as f32 / 16.0, (light & 0xFF) as f32 / 16.0)
}
