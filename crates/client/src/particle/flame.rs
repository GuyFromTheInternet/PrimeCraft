//! A torch's or a furnace's flame (Java: `client.particle.FlameParticle`). It stays on what burns, not a thing of its
//! own in the air: the smoke from it goes with the wind. It shines by its own fire while young, then fades into the
//! light round it.

use super::{Particle, ParticleBase, SpriteRef, math_random, particle_move, particle_render};
use crate::{particle_deref, particle_entity};
use pc_core::{EntityId, java};
use pc_render::particle::particle_sprites::ParticleSprite;
use pc_render::tesselator::Tesselator;
use pc_world::entity::entity::entity_get_light_color;
use pc_world::level::Level;
use pc_world::light::light_color;

#[derive(Clone, Debug)]
pub struct FlameParticle {
    p: ParticleBase,
    o_size: f32,
}

particle_deref!(FlameParticle, p);
particle_entity!(FlameParticle);

impl FlameParticle {
    pub fn new(id: EntityId, x: f64, y: f64, z: f64, xd: f64, yd: f64, zd: f64) -> Self {
        let mut p = ParticleBase::new(id, x, y, z, xd, yd, zd);
        p.xd = p.xd * 0.01f32 as f64 + xd;
        p.yd = p.yd * 0.01f32 as f64 + yd;
        p.zd = p.zd * 0.01f32 as f64 + zd;
        // b1.7.3 jitters its own copies of x, y and z here, which nothing reads after: the draws stay, for the random.
        for _ in 0..3 {
            let _ = p.random.next_float() - p.random.next_float();
        }
        let o_size = p.size;
        p.r_col = 1.0;
        p.g_col = 1.0;
        p.b_col = 1.0;
        p.lifetime = (8.0 / (math_random() * 0.8 + 0.2)) as i32 + 4;
        p.no_physics = true;
        p.sprite = Some(SpriteRef::Particle(ParticleSprite::Flame));
        Self { p, o_size }
    }
}

impl Particle for FlameParticle {
    fn particle(&self) -> &ParticleBase {
        &self.p
    }

    fn particle_mut(&mut self) -> &mut ParticleBase {
        &mut self.p
    }

    fn render(&mut self, t: &mut Tesselator, view: &super::ParticleView<'_>, a: f32) {
        let s = super::min_f((self.p.age as f32 + a) / self.p.lifetime as f32, 1.0);
        self.p.size = self.o_size * (1.0 - s * s * 0.5);
        particle_render(self, t, view, a);
    }

    /// Shines with its own fire while young, and blooms, then fades into the light around it.
    fn get_light_color(&self, level: &Level, a: f32) -> i32 {
        let mut l = (self.p.age as f32 + a) / self.p.lifetime as f32;
        if l < 0.0 {
            l = 0.0;
        }
        if l > 1.0 {
            l = 1.0;
        }
        let light = entity_get_light_color(&self.p, level);
        let mut block = light & 0xFF;
        block += ((240 - block) as f32 * (1.0 - l)) as i32;
        light_color::glowing(light & 0xFF0000 | block, java::round_f32(15.0 * (1.0 - l)))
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
        let (xd, yd, zd) = (p.xd, p.yd, p.zd);
        particle_move(self, level, xd, yd, zd);
        let p = &mut self.p;
        p.xd *= 0.96f32 as f64;
        p.yd *= 0.96f32 as f64;
        p.zd *= 0.96f32 as f64;
        if p.on_ground {
            p.xd *= 0.7f32 as f64;
            p.zd *= 0.7f32 as f64;
        }
    }

    fn kind_name(&self) -> String {
        "FlameParticle".into()
    }
}
