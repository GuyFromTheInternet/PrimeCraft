//! A spark drawn into a portal (Java: `client.particle.PortalParticle`): it keeps to its own path into the portal, so
//! the wind does not take it, and lights up as it nears it.

use super::{Particle, ParticleBase, SpriteRef, math_random, min_f, particle_render};
use crate::{particle_deref, particle_entity};
use pc_core::{EntityId, java};
use pc_render::particle::particle_sprites::ParticleSprite;
use pc_render::tesselator::Tesselator;
use pc_world::entity::entity::entity_get_light_color;
use pc_world::level::Level;
use pc_world::light::light_color;

#[derive(Clone, Debug)]
pub struct PortalParticle {
    p: ParticleBase,
    o_size: f32,
    x_start: f64,
    y_start: f64,
    z_start: f64,
}

particle_deref!(PortalParticle, p);
particle_entity!(PortalParticle);

impl PortalParticle {
    pub fn new(id: EntityId, x: f64, y: f64, z: f64, xd: f64, yd: f64, zd: f64) -> Self {
        let mut p = ParticleBase::new(id, x, y, z, xd, yd, zd);
        p.xd = xd;
        p.yd = yd;
        p.zd = zd;
        // Java sets the place's fields and not its box, which stays where the particle was made.
        p.x = x;
        p.y = y;
        p.z = z;
        let br = p.random.next_float() * 0.6 + 0.4;
        p.size = p.random.next_float() * 0.2 + 0.5;
        let o_size = p.size;
        p.r_col = 1.0 * br;
        p.g_col = 1.0 * br;
        p.b_col = 1.0 * br;
        p.g_col *= 0.3;
        p.r_col *= 0.9;
        p.lifetime = (math_random() * 10.0) as i32 + 40;
        p.no_physics = true;
        p.sprite = ParticleSprite::generic((math_random() * 8.0) as i32).map(SpriteRef::Particle);
        // It keeps to its own path into the portal: the wind does not take it (see drift).
        Self { p, o_size, x_start: x, y_start: y, z_start: z }
    }
}

impl Particle for PortalParticle {
    fn particle(&self) -> &ParticleBase {
        &self.p
    }

    fn particle_mut(&mut self) -> &mut ParticleBase {
        &mut self.p
    }

    fn render(&mut self, t: &mut Tesselator, view: &super::ParticleView<'_>, a: f32) {
        let mut s = (self.p.age as f32 + a) / self.p.lifetime as f32;
        s = 1.0 - s;
        s *= s;
        s = 1.0 - s;
        self.p.size = self.o_size * s;
        particle_render(self, t, view, a);
    }

    /// Glows faintly, and lights up as it nears the portal.
    fn get_light_color(&self, level: &Level, _a: f32) -> i32 {
        let light = entity_get_light_color(&self.p, level);
        let mut pos = min_f(self.p.age as f32 / self.p.lifetime as f32, 1.0);
        pos *= pos;
        pos *= pos;
        let mut block = light & 0xFF;
        block += ((240 - block) as f32 * pos) as i32;
        light_color::glowing(light & 0xFF0000 | block, java::round_f32(15.0 * (0.35 + 0.65 * pos)))
    }

    fn tick(&mut self, _level: &mut Level) {
        let p = &mut self.p;
        p.xo = p.x;
        p.yo = p.y;
        p.zo = p.z;
        // At the portal once its life is over, where it shrinks away.
        let mut pos = min_f(p.age as f32 / p.lifetime as f32, 1.0);
        let a = pos;
        pos = -pos + pos * pos * 2.0;
        pos = 1.0 - pos;
        p.x = self.x_start + p.xd * pos as f64;
        p.y = self.y_start + p.yd * pos as f64 + (1.0 - a) as f64;
        p.z = self.z_start + p.zd * pos as f64;
        let age = p.age;
        p.age += 1;
        if age >= p.lifetime {
            p.remove();
        }
    }

    fn kind_name(&self) -> String {
        "PortalParticle".into()
    }
}
