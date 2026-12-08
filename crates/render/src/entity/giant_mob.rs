//! `client.renderer.entity.GiantMobRenderer`'s override of [`MobRenderer`](super::mob::MobRenderer): a zombie six
//! times the size.

use super::EntityContext;

/// The scale Java's dispatcher made the giant's renderer with.
pub const GIANT_SCALE: f32 = 6.0;

/// `scale`.
pub(crate) fn scale(c: &mut EntityContext<'_>) {
    c.rs.scale(GIANT_SCALE, GIANT_SCALE, GIANT_SCALE);
}
