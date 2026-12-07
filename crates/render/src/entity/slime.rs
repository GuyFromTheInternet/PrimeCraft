//! `client.renderer.entity.SlimeRenderer`'s overrides of [`MobRenderer`]: the inner body, then the clear outer one
//! blended over it, squashed as it lands and stretched as it jumps.
//!
//! Java's slime renderer kept its outer model in a field of its own that hid `MobRenderer.armor`, and set the armour
//! to it on its first draw: until a slime is first drawn the renderer has no armour model, as here.

use super::EntityContext;
use super::mob::MobRenderer;
use pc_world::entity::Entity;
use pc_world::entity::monster::Slime;

/// `prepareArmor`: the outer body on layer 0, blended; layer 1 puts the state back.
pub(crate) fn prepare_armor(r: &mut MobRenderer, c: &mut EntityContext<'_>, layer: i32) -> bool {
    if layer == 0 {
        r.set_armor(0);
        c.rs.enable_blend();
        c.rs.blend_func_gl(770, 771);
        return true;
    }
    if layer == 1 {
        c.rs.disable_blend();
        c.rs.color(1.0, 1.0, 1.0, 1.0);
    }
    false
}

/// `scale`: as big as it is, squashed or stretched by its squish.
pub(crate) fn scale(c: &mut EntityContext<'_>, e: &dyn Entity, a: f32) {
    let Some(slime) = e.downcast_ref::<Slime>() else { return };
    let size = slime.get_slime_size();
    let ss = (slime.o_squish + (slime.squish - slime.o_squish) * a) / (size as f32 * 0.5 + 1.0);
    let w = 1.0 / (ss + 1.0);
    let s = size as f32;
    c.rs.scale(w * s, 1.0 / w * s, w * s);
}
