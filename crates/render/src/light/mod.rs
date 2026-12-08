//! PrimeCraft's light on the world (Java: `WorldLight`, `LightSources`, `LightVolume`, `FallingLight` and `SunShadow`
//! in `net.minecraft.client.renderer`): the colours of the sky's, the sun's and the torches' light for the frame, the
//! light round the camera in a grid the shaders read at every corner, the moving lights and the falling blocks in it,
//! and the sun's shadows. This is PrimeCraft's own lighting, not b1.7.3's; the Java and its GLSL are the reference.
//!
//! A frame, in `GameRenderer.renderLevel`'s order ([`crate::game_renderer::GameRenderer::begin_frame`] runs the first
//! three, given the world):
//! 1. the atmosphere prepared, then [`WorldLight::update`] and the atmosphere's frame uniforms;
//! 2. [`LightVolume::update`] (the level renderer's, [`crate::level_renderer::LevelRenderer::light_volume_mut`]);
//! 3. [`SunShadow::render`], which draws the terrain, the entities and the block entities into the shadow map through
//!    [`crate::level_renderer::LevelRenderer::render_shadow_casters`];
//! 4. the scene, with [`WorldLight::turn_on`] and [`WorldLight::turn_off`] round what the world's light lights.
//!
//! The frame uniforms these write (the light's colours, the volume's place, the shadow map's matrix) reach the shaders
//! with the frame's next [`crate::gpu::RenderSystem::upload_frame`].
//!
//! The item lights, the two lights mobs and held items are shaded by, are [`item_lighting`] (WP17's).

pub mod falling_light;
pub mod item_lighting;
pub mod light_sources;
pub mod light_volume;
pub mod sun_shadow;
pub mod world_light;

pub use falling_light::FallingLight;
pub use light_sources::LightSources;
pub use light_volume::{LightVolume, VolumeSink};
pub use sun_shadow::{ShadowBox, ShadowFit, ShadowFitter, SunShadow};
pub use world_light::{AtmosphereLight, LightView, WorldLight};
