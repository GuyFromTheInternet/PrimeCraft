//! `client.renderer.entity.CreeperRenderer`'s overrides of [`MobRenderer`]: the creeper swells and flashes white as it
//! is about to explode, and a charged one wears a moving glow.

use super::EntityContext;
use super::mob::MobRenderer;
use crate::gpu::MatrixMode;
use pc_core::mth;
use pc_world::entity::Entity;
use pc_world::entity::monster::Creeper;

/// `scale`: it swells as it is about to explode, wobbling.
pub(crate) fn scale(c: &mut EntityContext<'_>, e: &dyn Entity, a: f32) {
    let Some(creeper) = e.downcast_ref::<Creeper>() else { return };
    let mut g = creeper.get_swelling(a);
    let wobble = 1.0 + mth::sin(g * 100.0) * g * 0.01;
    if g < 0.0 {
        g = 0.0;
    }
    if g > 1.0 {
        g = 1.0;
    }
    g *= g;
    g *= g;
    let s = (1.0 + g * 0.4) * wobble;
    let hs = (1.0 + g * 0.1) / wobble;
    c.rs.scale(s, hs, s);
}

/// `getOverlayColor`: white every other moment as it swells, coming on and going off quickly (`Creeper.getFlash`).
pub(crate) fn get_overlay_color(e: &dyn Entity, a: f32) -> i32 {
    let Some(creeper) = e.downcast_ref::<Creeper>() else { return 0 };
    let step = creeper.get_swelling(a);
    let mut alpha = (step * 0.2 * creeper.get_flash(a) * 255.0) as i32;
    alpha = alpha.clamp(0, 255);
    let (r, g, b) = (255, 255, 255);
    alpha << 24 | r << 16 | g << 8 | b
}

/// `prepareArmor`: a charged creeper's glow on layer 1, its texture sliding with time, added on unlit; layer 2 puts
/// the state back.
pub(crate) fn prepare_armor(
    r: &mut MobRenderer,
    c: &mut EntityContext<'_>,
    e: &dyn Entity,
    layer: i32,
    a: f32,
) -> bool {
    let Some(creeper) = e.downcast_ref::<Creeper>() else { return false };
    if creeper.is_powered() {
        if layer == 1 {
            let time = e.base().tick_count as f32 + a;
            c.bind_texture("/armor/power.png");
            c.rs.matrix_mode(MatrixMode::Texture);
            c.rs.load_identity();
            let uo = time * 0.01;
            let vo = time * 0.01;
            c.rs.translate(uo, vo, 0.0);
            r.set_armor(0);
            c.rs.matrix_mode(MatrixMode::ModelView);
            c.rs.enable_blend();
            let br = 0.5;
            c.rs.color(br, br, br, 1.0);
            c.rs.disable_lighting();
            c.rs.blend_func_gl(1, 1);
            return true;
        }
        if layer == 2 {
            c.rs.matrix_mode(MatrixMode::Texture);
            c.rs.load_identity();
            c.rs.matrix_mode(MatrixMode::ModelView);
            c.rs.enable_lighting();
            c.rs.disable_blend();
        }
    }
    false
}
