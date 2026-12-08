//! `client.renderer.entity.FishingHookRenderer`: the bobber, facing the camera, and the line from the rod's tip to it,
//! sagging.

use super::{EntityContext, icon_rect};
use crate::gpu::Mode;
use crate::textures::AtlasKind;
use pc_core::{Vec3, mth};
use pc_world::block::Icon;
use pc_world::entity::Entity;
use pc_world::entity::projectile::FishingHook;

/// The particle atlas's bobber (`ParticleSprites.fishingHook`).
pub const HOOK_SPRITE: &str = "fishing_hook";

/// `render`.
pub fn render(c: &mut EntityContext<'_>, e: &dyn Entity, x: f64, y: f64, z: f64, a: f32) {
    let Some(hook) = e.downcast_ref::<FishingHook>() else { return };
    c.rs.push_matrix();
    c.rs.translate(x as f32, y as f32, z as f32);
    c.rs.scale(0.5, 0.5, 0.5);
    c.bind_particle_atlas();
    let sprite = icon_rect(c.textures, AtlasKind::Particles, Icon::new(HOOK_SPRITE));
    super::item_sprite::billboard(c, sprite.u0, sprite.u1, sprite.v0, sprite.v1, 0.5);
    c.rs.pop_matrix();

    let Some(owner) = hook.owner.and_then(|id| c.level.entities.get(id)) else { return };
    let o = owner.base();
    let pi = std::f32::consts::PI;
    let swing = owner.as_mob().map_or(0.0, |m| m.mob().get_attack_anim(a));
    let swing2 = mth::sin(mth::sqrt(swing) * pi);
    let mut hand_offset = Vec3::new(-0.5, 0.03, 0.8);
    hand_offset.x_rot(-(o.x_rot_o + (o.x_rot - o.x_rot_o) * a) * pi / 180.0);
    hand_offset.y_rot(-(o.y_rot_o + (o.y_rot - o.y_rot_o) * a) * pi / 180.0);
    hand_offset.y_rot(swing2 * 0.5);
    hand_offset.x_rot(-swing2 * 0.7);
    let ad = a as f64;
    let mut xp = o.xo + (o.x - o.xo) * ad + hand_offset.x;
    let mut yp = o.yo + (o.y - o.yo) * ad + hand_offset.y;
    let mut zp = o.zo + (o.z - o.zo) * ad + hand_offset.z;
    if c.camera.options.third_person_view {
        let body = owner.as_mob().map_or(0.0, |m| {
            let m = m.mob();
            m.y_body_rot_o + (m.y_body_rot - m.y_body_rot_o) * a
        });
        let rr = body * pi / 180.0;
        let ss = mth::sin(rr) as f64;
        let cc = mth::cos(rr) as f64;
        xp = o.xo + (o.x - o.xo) * ad - cc * 0.35 - ss * 0.85;
        yp = o.yo + (o.y - o.yo) * ad - 0.45;
        zp = o.zo + (o.z - o.zo) * ad - ss * 0.35 + cc * 0.85;
    }
    let b = e.base();
    let xh = b.xo + (b.x - b.xo) * ad;
    let yh = b.yo + (b.y - b.yo) * ad + 0.25;
    let zh = b.zo + (b.z - b.zo) * ad;
    let xa = (xp - xh) as f32 as f64;
    let ya = (yp - yh) as f32 as f64;
    let za = (zp - zh) as f32 as f64;
    c.rs.disable_texture();
    c.rs.disable_lighting();
    let t = &mut *c.t;
    t.begin_mode(Mode::LineStrip);
    t.color_rgb(0);
    let steps = 16;
    for i in 0..=steps {
        let aa = (i as f32 / steps as f32) as f64;
        t.vertex(x + xa * aa, y + ya * (aa * aa + aa) * 0.5 + 0.25, z + za * aa);
    }
    t.end(c.rs);
    c.rs.enable_lighting();
    c.rs.enable_texture();
}
