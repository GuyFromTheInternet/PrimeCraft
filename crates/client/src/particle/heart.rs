//! A heart over a tamed wolf (Java: `client.particle.HeartParticle`): a sign drawn over the mob, not a thing in the
//! air, so the wind leaves it be.

use super::smoke::grown;
use super::{Particle, ParticleBase, SpriteRef, particle_move, particle_render};
use crate::{particle_deref, particle_entity};
use pc_core::EntityId;
use pc_render::particle::particle_sprites::ParticleSprite;
use pc_render::tesselator::Tesselator;
use pc_world::level::Level;

#[derive(Clone, Debug)]
pub struct HeartParticle {
    p: ParticleBase,
    o_size: f32,
}

particle_deref!(HeartParticle, p);
particle_entity!(HeartParticle);

impl HeartParticle {
    /// `new HeartParticle(level, x, y, z, xa, ya, za, scale)`; "heart" is scale 2.
    pub fn new(id: EntityId, x: f64, y: f64, z: f64, scale: f32) -> Self {
        let mut p = ParticleBase::new(id, x, y, z, 0.0, 0.0, 0.0);
        p.xd *= 0.01f32 as f64;
        p.yd *= 0.01f32 as f64;
        p.zd *= 0.01f32 as f64;
        p.yd += 0.1;
        p.size *= 0.75;
        p.size *= scale;
        let o_size = p.size;
        p.lifetime = 16;
        p.no_physics = false;
        p.sprite = Some(SpriteRef::Particle(ParticleSprite::Heart));
        Self { p, o_size }
    }
}

/// The tick a heart and a note share: rises, slowing by `keep`, and slides along what it meets.
pub(crate) fn sign_tick<P: Particle>(this: &mut P, level: &mut Level, keep: f32) {
    let p = this.particle_mut();
    p.xo = p.x;
    p.yo = p.y;
    p.zo = p.z;
    let age = p.age;
    p.age += 1;
    if age >= p.lifetime {
        p.remove();
    }
    let (xd, yd, zd) = (p.xd, p.yd, p.zd);
    particle_move(this, level, xd, yd, zd);
    let p = this.particle_mut();
    if p.y == p.yo {
        p.xd *= 1.1;
        p.zd *= 1.1;
    }
    p.xd *= keep as f64;
    p.yd *= keep as f64;
    p.zd *= keep as f64;
    if p.on_ground {
        p.xd *= 0.7f32 as f64;
        p.zd *= 0.7f32 as f64;
    }
}

impl Particle for HeartParticle {
    fn particle(&self) -> &ParticleBase {
        &self.p
    }

    fn particle_mut(&mut self) -> &mut ParticleBase {
        &mut self.p
    }

    fn render(&mut self, t: &mut Tesselator, view: &super::ParticleView<'_>, a: f32) {
        self.p.size = self.o_size * grown(self.p.age, self.p.lifetime, a);
        particle_render(self, t, view, a);
    }

    fn tick(&mut self, level: &mut Level) {
        sign_tick(self, level, 0.86);
    }

    fn kind_name(&self) -> String {
        "HeartParticle".into()
    }
}
