//! Powder snow thrown up (Java: `client.particle.SnowShovelParticle`): flakes of ice some 4 millimetres across, all
//! surface, which hang in the air, go with the wind, and lie flat where they come down until a gust lifts them.

use super::smoke::{frame_by_age, grown};
use super::{Particle, ParticleBase, math_random, move_touching, particle_render};
use crate::{particle_deref, particle_entity};
use pc_core::EntityId;
use pc_render::tesselator::Tesselator;
use pc_world::level::Level;

#[derive(Clone, Debug)]
pub struct SnowShovelParticle {
    p: ParticleBase,
    o_size: f32,
}

particle_deref!(SnowShovelParticle, p);
particle_entity!(SnowShovelParticle);

impl SnowShovelParticle {
    /// `new SnowShovelParticle(level, x, y, z, xa, ya, za, scale)`; "snowshovel" is scale 1.
    pub fn new(id: EntityId, x: f64, y: f64, z: f64, xa: f64, ya: f64, za: f64, scale: f32) -> Self {
        let mut p = ParticleBase::new(id, x, y, z, xa, ya, za);
        p.xd *= 0.1f32 as f64;
        p.yd *= 0.1f32 as f64;
        p.zd *= 0.1f32 as f64;
        p.xd += xa;
        p.yd += ya;
        p.zd += za;
        let c = 1.0 - (math_random() * 0.3f32 as f64) as f32;
        p.r_col = c;
        p.g_col = c;
        p.b_col = c;
        p.size *= 0.75;
        p.size *= scale;
        let o_size = p.size;
        p.lifetime = (8.0 / (math_random() * 0.8 + 0.2)) as i32;
        p.lifetime = (p.lifetime as f32 * scale) as i32;
        p.no_physics = false;
        p.soft = true;
        // Powder snow, flakes of ice some 4 millimetres across, all surface: it hangs in the air and goes with the wind.
        p.flake_of(0.06, 0.004);
        p.end_ticks = 0;
        Self { p, o_size }
    }
}

impl Particle for SnowShovelParticle {
    fn particle(&self) -> &ParticleBase {
        &self.p
    }

    fn particle_mut(&mut self) -> &mut ParticleBase {
        &mut self.p
    }

    /// Thins away over the last three fifths of its life, as the powder scatters.
    fn alpha(&self, a: f32) -> f32 {
        self.p.alpha_base(a) * self.p.thinning(a, 0.4)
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
        p.yd -= 0.03;
        // Lying, it lies flat; the wind lifts it off again in a gust (drift, moveTouching).
        move_touching(self, level);
    }

    fn kind_name(&self) -> String {
        "SnowShovelParticle".into()
    }
}
