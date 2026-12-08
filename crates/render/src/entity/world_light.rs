//! The calls the entity, item and block entity renderers make to `WorldLight` (Java: `client.renderer.WorldLight`),
//! as Java made them, with the entity or the stack: each hands what it reads of them to WP16's [`WorldLight`].

use crate::gpu::RenderSystem;
use crate::light::WorldLight;
use crate::sky::WorldLightColor;
use pc_world::entity::Entity;
use pc_world::entity::entity::entity_get_light_color;
use pc_world::item::ItemStack;
use pc_world::level::Level;

/// `forEntity(entity, a)`: the light an entity is drawn in, the light where it is, and its own fire's if it burns.
pub fn for_entity(rs: &mut RenderSystem, e: &dyn Entity, level: &Level) {
    WorldLight::for_entity(rs, entity_get_light_color(e.base(), level), e.base().is_on_fire());
}

/// `suspend()`: stops lighting by the world's light, for something that shines by itself, and tells whether it was on.
pub fn suspend(rs: &mut RenderSystem) -> bool {
    WorldLight::suspend(rs)
}

/// `resume(wasOn)`.
pub fn resume(rs: &mut RenderSystem, was_on: bool) {
    WorldLight::resume(rs, was_on);
}

/// `forItem(light, item)`: the light an item drawn as a flat sprite is drawn in: shining by itself if it is a block
/// that gives off light.
pub fn for_item(light: i32, item: Option<&ItemStack>) -> i32 {
    WorldLight::for_item(light, item.map(|item| item.id))
}

/// `luminance(light)`: how bright a light looks, 0 to 1, in the frame's light (WP16's `WorldLight`, or a stand-in).
pub fn luminance(light: i32, colors: &dyn WorldLightColor) -> f32 {
    let c = color_of(light, colors);
    (c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11).min(1.0)
}

/// `colorOf(light)`: the colour of a light on something lit from all round, in the frame's light.
pub fn color_of(light: i32, colors: &dyn WorldLightColor) -> [f32; 3] {
    colors.color_at((light >> 16 & 0xFF) as f32 / 16.0, (light & 0xFF) as f32 / 16.0)
}
