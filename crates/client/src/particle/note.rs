//! A note over a note block (Java: `client.particle.NoteParticle`), coloured by its pitch: a sign drawn over the
//! block, not a thing in the air, so the wind leaves it be.

use super::heart::sign_tick;
use super::smoke::grown;
use super::{Particle, ParticleBase, SpriteRef, particle_render};
use crate::{particle_deref, particle_entity};
use pc_core::{EntityId, mth};
use pc_render::particle::particle_sprites::ParticleSprite;
use pc_render::tesselator::Tesselator;
use pc_world::level::Level;
use std::f32::consts::PI;

#[derive(Clone, Debug)]
pub struct NoteParticle {
    p: ParticleBase,
    o_size: f32,
}

particle_deref!(NoteParticle, p);
particle_entity!(NoteParticle);

impl NoteParticle {
    /// `new NoteParticle(level, x, y, z, xa, ya, za, scale)`: `xa` is the pitch's colour, 0 to 1; "note" is scale 2.
    pub fn new(id: EntityId, x: f64, y: f64, z: f64, xa: f64, scale: f32) -> Self {
        let mut p = ParticleBase::new(id, x, y, z, 0.0, 0.0, 0.0);
        p.xd *= 0.01f32 as f64;
        p.yd *= 0.01f32 as f64;
        p.zd *= 0.01f32 as f64;
        p.yd += 0.2;
        p.r_col = mth::sin((xa as f32 + 0.0) * PI * 2.0) * 0.65 + 0.35;
        p.g_col = mth::sin((xa as f32 + 0.333_333_34) * PI * 2.0) * 0.65 + 0.35;
        p.b_col = mth::sin((xa as f32 + 0.666_666_7) * PI * 2.0) * 0.65 + 0.35;
        p.size *= 0.75;
        p.size *= scale;
        let o_size = p.size;
        p.lifetime = 6;
        p.no_physics = false;
        p.sprite = Some(SpriteRef::Particle(ParticleSprite::Note));
        Self { p, o_size }
    }
}

impl Particle for NoteParticle {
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
        sign_tick(self, level, 0.66);
    }

    fn kind_name(&self) -> String {
        "NoteParticle".into()
    }
}
