//! Smoke (Java: `client.particle.SmokeParticle`): a soft puff of the air itself, warm and sooty, that rises, spreads
//! and thins away; "smoke" and, two and a half times as big, "largesmoke".

use super::{Particle, ParticleBase, SpriteRef, particle_move, particle_render};
use crate::{particle_deref, particle_entity};
use pc_core::EntityId;
use pc_render::particle::particle_sprites::ParticleSprite;
use pc_render::tesselator::Tesselator;
use pc_world::level::Level;

#[derive(Clone, Debug)]
pub struct SmokeParticle {
    p: ParticleBase,
    o_size: f32,
}

particle_deref!(SmokeParticle, p);
particle_entity!(SmokeParticle);

impl SmokeParticle {
    /// `new SmokeParticle(level, x, y, z, xa, ya, za, scale)`; "smoke" is scale 1.
    pub fn new(id: EntityId, x: f64, y: f64, z: f64, xa: f64, ya: f64, za: f64, scale: f32) -> Self {
        let mut p = ParticleBase::new(id, x, y, z, 0.0, 0.0, 0.0);
        p.xd *= 0.1f32 as f64;
        p.yd *= 0.1f32 as f64;
        p.zd *= 0.1f32 as f64;
        p.xd += xa;
        p.yd += ya;
        p.zd += za;
        let c = (super::math_random() * 0.3f32 as f64) as f32;
        p.r_col = c;
        p.g_col = c;
        p.b_col = c;
        p.size *= 0.75;
        p.size *= scale;
        let o_size = p.size;
        p.lifetime = (8.0 / (super::math_random() * 0.8 + 0.2)) as i32;
        p.lifetime = (p.lifetime as f32 * scale) as i32;
        p.no_physics = false;
        p.soft = true;
        // Smoke is the air itself, warm and sooty: it goes as the air goes.
        p.of_the_air();
        p.end_ticks = 0;
        Self { p, o_size }
    }
}

/// `generic(7 - age * 8 / lifetime)`: the puff's frame by its age. A lifetime of 0 threw in Java; it shows nothing.
pub(crate) fn frame_by_age(age: i32, lifetime: i32) -> Option<SpriteRef> {
    if lifetime == 0 {
        return None;
    }
    ParticleSprite::generic(7 - age.wrapping_mul(8) / lifetime).map(SpriteRef::Particle)
}

/// Grows to its size over its first thirty-second of life (`(age + a) / lifetime * 32`, held to 0 to 1).
pub(crate) fn grown(age: i32, lifetime: i32, a: f32) -> f32 {
    let l = (age as f32 + a) / lifetime as f32 * 32.0;
    let l = if l < 0.0 { 0.0 } else { l };
    if l > 1.0 { 1.0 } else { l }
}

impl Particle for SmokeParticle {
    fn particle(&self) -> &ParticleBase {
        &self.p
    }

    fn particle_mut(&mut self) -> &mut ParticleBase {
        &mut self.p
    }

    /// Thins away over the last half of its life, as the smoke spreads into the air.
    fn alpha(&self, a: f32) -> f32 {
        self.p.alpha_base(a) * self.p.thinning(a, 0.5)
    }

    fn render(&mut self, t: &mut Tesselator, view: &super::ParticleView<'_>, a: f32) {
        self.p.size = self.o_size * grown(self.p.age, self.p.lifetime, a);
        particle_render(self, t, view, a);
    }

    fn tick(&mut self, level: &mut Level) {
        let p = &mut self.p;
        p.xo = p.x;
        p.yo = p.y;
        p.zo = p.z;
        let age = p.age;
        p.age += 1;
        if age >= p.lifetime {
            p.remove();
        }
        p.sprite = frame_by_age(p.age, p.lifetime);
        p.yd += 0.004;
        let (xd, yd, zd) = (p.xd, p.yd, p.zd);
        particle_move(self, level, xd, yd, zd);
        let p = &mut self.p;
        if p.y == p.yo {
            p.xd *= 1.1;
            p.zd *= 1.1;
        }
        p.slow_in_air(0.96);
        if p.on_ground {
            p.xd *= 0.7f32 as f64;
            p.zd *= 0.7f32 as f64;
        }
    }

    fn kind_name(&self) -> String {
        "SmokeParticle".into()
    }
}
