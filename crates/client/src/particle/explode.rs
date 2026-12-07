//! A puff of an explosion (Java: `client.particle.ExplodeParticle`): smoke and dust, the air itself, going as the air
//! goes and thinning away as it clears.

use super::smoke::frame_by_age;
use super::{Particle, ParticleBase, math_random, particle_move};
use crate::{particle_deref, particle_entity};
use pc_core::EntityId;
use pc_world::level::Level;

#[derive(Clone, Debug)]
pub struct ExplodeParticle {
    p: ParticleBase,
}

particle_deref!(ExplodeParticle, p);
particle_entity!(ExplodeParticle);

impl ExplodeParticle {
    pub fn new(id: EntityId, x: f64, y: f64, z: f64, xa: f64, ya: f64, za: f64) -> Self {
        let mut p = ParticleBase::new(id, x, y, z, xa, ya, za);
        p.xd = xa + ((math_random() * 2.0 - 1.0) as f32 * 0.05) as f64;
        p.yd = ya + ((math_random() * 2.0 - 1.0) as f32 * 0.05) as f64;
        p.zd = za + ((math_random() * 2.0 - 1.0) as f32 * 0.05) as f64;
        let c = p.random.next_float() * 0.3 + 0.7;
        p.r_col = c;
        p.g_col = c;
        p.b_col = c;
        p.size = p.random.next_float() * p.random.next_float() * 6.0 + 1.0;
        p.lifetime = (16.0 / (p.random.next_float() as f64 * 0.8 + 0.2)) as i32 + 2;
        p.soft = true;
        // A puff of smoke and dust: the air itself, going as the air goes.
        p.of_the_air();
        p.end_ticks = 0;
        Self { p }
    }
}

impl Particle for ExplodeParticle {
    fn particle(&self) -> &ParticleBase {
        &self.p
    }

    fn particle_mut(&mut self) -> &mut ParticleBase {
        &mut self.p
    }

    /// Thins away over the last three fifths of its life, as the puff clears.
    fn alpha(&self, a: f32) -> f32 {
        self.p.alpha_base(a) * self.p.thinning(a, 0.4)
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
        p.slow_in_air(0.9);
        if p.on_ground {
            p.xd *= 0.7f32 as f64;
            p.zd *= 0.7f32 as f64;
        }
    }

    fn kind_name(&self) -> String {
        "ExplodeParticle".into()
    }
}
