//! Redstone dust in the air (Java: `client.particle.RedDustParticle`): dust too fine to settle, which hangs in the
//! air, goes as the air goes, and thins away.

use super::smoke::{frame_by_age, grown};
use super::{Particle, ParticleBase, math_random, particle_move, particle_render};
use crate::{particle_deref, particle_entity};
use pc_core::EntityId;
use pc_render::tesselator::Tesselator;
use pc_world::level::Level;

#[derive(Clone, Debug)]
pub struct RedDustParticle {
    p: ParticleBase,
    o_size: f32,
}

particle_deref!(RedDustParticle, p);
particle_entity!(RedDustParticle);

impl RedDustParticle {
    /// `new RedDustParticle(level, x, y, z, r, g, b)`: "reddust", whose motion is its colour.
    pub fn new(id: EntityId, x: f64, y: f64, z: f64, r: f32, g: f32, b: f32) -> Self {
        Self::with_scale(id, x, y, z, 1.0, r, g, b)
    }

    /// The Java's long constructor, its parameters named as Java named them: `r_col` is the scale and the colour is
    /// `g_col`, `b_col` and `scale`.
    pub fn with_scale(id: EntityId, x: f64, y: f64, z: f64, r_col: f32, g_col: f32, b_col: f32, scale: f32) -> Self {
        let mut p = ParticleBase::new(id, x, y, z, 0.0, 0.0, 0.0);
        p.xd *= 0.1f32 as f64;
        p.yd *= 0.1f32 as f64;
        p.zd *= 0.1f32 as f64;
        let g_col = if g_col == 0.0 { 1.0 } else { g_col };
        let brr = math_random() as f32 * 0.4 + 0.6;
        p.r_col = ((math_random() * 0.2f32 as f64) as f32 + 0.8) * g_col * brr;
        p.g_col = ((math_random() * 0.2f32 as f64) as f32 + 0.8) * b_col * brr;
        p.b_col = ((math_random() * 0.2f32 as f64) as f32 + 0.8) * scale * brr;
        p.size *= 0.75;
        p.size *= r_col;
        let o_size = p.size;
        p.lifetime = (8.0 / (math_random() * 0.8 + 0.2)) as i32;
        p.lifetime = (p.lifetime as f32 * r_col) as i32;
        p.no_physics = false;
        p.soft = true;
        // Dust too fine to settle: it hangs in the air and goes as the air goes.
        p.of_the_air();
        p.end_ticks = 0;
        Self { p, o_size }
    }
}

impl Particle for RedDustParticle {
    fn particle(&self) -> &ParticleBase {
        &self.p
    }

    fn particle_mut(&mut self) -> &mut ParticleBase {
        &mut self.p
    }

    /// Thins away over the last half of its life, as the dust settles out of sight.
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
        "RedDustParticle".into()
    }
}
