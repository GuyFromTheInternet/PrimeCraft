//! `client.renderer.entity.GhastRenderer`'s override of [`MobRenderer`](super::mob::MobRenderer): a ghast is huge, and
//! squashes as it charges a fireball.

use super::EntityContext;
use pc_world::entity::Entity;
use pc_world::entity::monster::Ghast;

/// `scale`.
pub(crate) fn scale(c: &mut EntityContext<'_>, e: &dyn Entity, a: f32) {
    let Some(ghast) = e.downcast_ref::<Ghast>() else { return };
    let mut ss = (ghast.o_charge as f32 + (ghast.charge - ghast.o_charge) as f32 * a) / 20.0;
    if ss < 0.0 {
        ss = 0.0;
    }
    ss = 1.0 / (ss * ss * ss * ss * ss * 2.0 + 1.0);
    let s = (8.0 + ss) / 2.0;
    let hs = (8.0 + 1.0 / ss) / 2.0;
    c.rs.scale(hs, s, hs);
    c.rs.color(1.0, 1.0, 1.0, 1.0);
}
