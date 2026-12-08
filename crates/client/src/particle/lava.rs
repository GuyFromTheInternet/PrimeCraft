//! A drop of lava thrown up from a lava pool (Java: `client.particle.LavaParticle`): a blob of molten rock, far too
//! heavy for the wind, that shines by itself, smokes as it flies, and splats where it lands.

use super::{Particle, ParticleBase, SpriteRef, math_random, min_f, move_touching, particle_render};
use crate::{particle_deref, particle_entity};
use pc_core::EntityId;
use pc_render::particle::particle_sprites::ParticleSprite;
use pc_render::tesselator::Tesselator;
use pc_world::entity::entity::entity_get_light_color;
use pc_world::level::Level;
use pc_world::light::light_color;

#[derive(Clone, Debug)]
pub struct LavaParticle {
    p: ParticleBase,
    o_size: f32,
}

particle_deref!(LavaParticle, p);
particle_entity!(LavaParticle);

impl LavaParticle {
    pub fn new(id: EntityId, x: f64, y: f64, z: f64) -> Self {
        let mut p = ParticleBase::new(id, x, y, z, 0.0, 0.0, 0.0);
        p.xd *= 0.8f32 as f64;
        p.yd *= 0.8f32 as f64;
        p.zd *= 0.8f32 as f64;
        p.yd = (p.random.next_float() * 0.4 + 0.05) as f64;
        p.r_col = 1.0;
        p.g_col = 1.0;
        p.b_col = 1.0;
        p.size *= p.random.next_float() * 2.0 + 0.2;
        let o_size = p.size;
        p.lifetime = (16.0 / (math_random() * 0.8 + 0.2)) as i32;
        p.no_physics = false;
        p.sprite = Some(SpriteRef::Particle(ParticleSprite::Lava));
        // A blob of molten rock as big as it is drawn, its dot half the width of its square: far too heavy for the wind.
        p.ball_of(2700.0, 0.1 * o_size);
        // It has shrunk to nothing by the end of its life.
        p.end_ticks = 0;
        Self { p, o_size }
    }
}

impl Particle for LavaParticle {
    fn particle(&self) -> &ParticleBase {
        &self.p
    }

    fn particle_mut(&mut self) -> &mut ParticleBase {
        &mut self.p
    }

    /// A drop of lava: it shines by itself, and blooms.
    fn get_light_color(&self, level: &Level, _a: f32) -> i32 {
        light_color::glowing(light_color::max(entity_get_light_color(&self.p, level), light_color::pack(0, 15)), 15)
    }

    fn render(&mut self, t: &mut Tesselator, view: &super::ParticleView<'_>, a: f32) {
        let s = min_f((self.p.age as f32 + a) / self.p.lifetime as f32, 1.0);
        self.p.size = self.o_size * (1.0 - s * s);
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
        let odds = p.age as f32 / p.lifetime as f32;
        if p.random.next_float() > odds {
            let (x, y, z, xd, yd, zd) = (p.x, p.y, p.z, p.xd, p.yd, p.zd);
            level.add_particle("smoke", x, y, z, xd, yd, zd);
        }
        let p = &mut self.p;
        p.yd -= 0.03;
        // Molten, it splats where it lands and sticks (moveTouching), rather than bouncing.
        move_touching(self, level);
    }

    fn kind_name(&self) -> String {
        "LavaParticle".into()
    }
}
