//! `client.renderer.entity.FallingTileRenderer`: falling sand or gravel, drawn as the world draws the block placed,
//! lit by the light round each of its corners there (`BlockRenderer::render_falling`), so that it looks the same as
//! the block it was and the block it becomes.

use super::EntityContext;
use crate::terrain::block_renderer::{BlockRenderer, FallingCover};
use pc_core::mth;
use pc_world::block::blocks;
use pc_world::entity::Entity;
use pc_world::entity::item::FallingBlock;

/// `render`. `cover` is the light volume's view of this frame's falling blocks (`// WP16:` `lightVolume`); without it
/// the places round the block are lit as the level has them.
#[allow(clippy::too_many_arguments)]
pub fn render(
    c: &mut EntityContext<'_>,
    e: &dyn Entity,
    x: f64,
    y: f64,
    z: f64,
    a: f32,
    cover: Option<&dyn FallingCover>,
) {
    let Some(tile) = e.downcast_ref::<FallingBlock>() else { return };
    let Some(tt) = blocks().get(tile.tile) else { return };
    let b = e.base();
    c.rs.push_matrix();
    c.rs.translate(x as f32, y as f32, z as f32);
    c.bind_block_atlas();
    c.rs.disable_lighting();
    let smooth = c.rs.is_smooth_light();
    c.rs.set_smooth_light(false);
    let ad = a as f64;
    let wx = b.x_old + (b.x - b.x_old) * ad - 0.5;
    let wy = b.y_old + (b.y - b.y_old) * ad - 0.5;
    let wz = b.z_old + (b.z - b.z_old) * ad - 0.5;
    {
        let mut renderer = BlockRenderer::new(c.level, c.icons, c.camera.options.mesh, c.t);
        if c.camera.options.shadow_pass {
            // Only its shape counts for the sun's shadow map: the light at one place will do.
            let (fx, fy, fz) = (mth::floor_f64(wx + 0.5), mth::floor_f64(wy + 0.5), mth::floor_f64(wz + 0.5));
            renderer.render_falling(tt, fx as f64, fy as f64, fz as f64, None);
        } else {
            renderer.render_falling(tt, wx, wy, wz, cover);
        }
    }
    c.t.end(c.rs);
    c.rs.set_smooth_light(smooth);
    c.rs.enable_lighting();
    c.rs.pop_matrix();
}
