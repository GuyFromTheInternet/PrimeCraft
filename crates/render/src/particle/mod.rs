//! The particles' drawing side (Java: the sprites of `client.particle` and the places `GameRenderer.renderLevel` drew
//! the particle engine at).
//!
//! The particles themselves live in the client (`pc_client::particle`), which pc-render cannot see. The level renderer
//! draws them at their places in the frame through [`ParticleLayers`], which the client's particle engine implements.

pub mod particle_sprites;

use crate::gpu::RenderSystem;
use crate::texture::stitcher::StitcherError;
use crate::textures::Textures;
use pc_world::level::Level;

/// What draws a frame's particles, at their three places in `GameRenderer.renderLevel`.
pub trait ParticleLayers {
    /// `renderLit`: the particles drawn with the entities, each its own way (footprints, an item flying to who picked
    /// it up), with the entities' light on.
    fn render_lit(
        &mut self,
        rs: &mut RenderSystem,
        textures: &mut Textures,
        level: &Level,
    ) -> Result<(), StitcherError>;

    /// `render`: the particles that face the camera, before the water.
    fn render(&mut self, rs: &mut RenderSystem, textures: &mut Textures, level: &Level) -> Result<(), StitcherError>;

    /// `renderSoft`: the soft particles (smoke, dust, falling leaves), over the water.
    fn render_soft(
        &mut self,
        rs: &mut RenderSystem,
        textures: &mut Textures,
        level: &Level,
    ) -> Result<(), StitcherError>;
}

/// No particles: what a frame draws without a particle engine.
pub struct NoParticles;

impl ParticleLayers for NoParticles {
    fn render_lit(&mut self, _: &mut RenderSystem, _: &mut Textures, _: &Level) -> Result<(), StitcherError> {
        Ok(())
    }

    fn render(&mut self, _: &mut RenderSystem, _: &mut Textures, _: &Level) -> Result<(), StitcherError> {
        Ok(())
    }

    fn render_soft(&mut self, _: &mut RenderSystem, _: &mut Textures, _: &Level) -> Result<(), StitcherError> {
        Ok(())
    }
}
