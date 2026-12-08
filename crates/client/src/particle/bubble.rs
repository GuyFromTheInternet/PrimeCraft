//! A bubble rising through water (Java: `client.particle.BubbleParticle`): it bursts, quickly, when it leaves the
//! water or its time is up.

use super::{Particle, ParticleBase, SpriteRef, math_random, particle_move};
use crate::{particle_deref, particle_entity};
use pc_core::{EntityId, mth};
use pc_render::particle::particle_sprites::ParticleSprite;
use pc_world::level::Level;
use pc_world::material;

#[derive(Clone, Debug)]
pub struct BubbleParticle {
    p: ParticleBase,
}

particle_deref!(BubbleParticle, p);
particle_entity!(BubbleParticle);

impl BubbleParticle {
    pub fn new(id: EntityId, x: f64, y: f64, z: f64, xa: f64, ya: f64, za: f64) -> Self {
        let mut p = ParticleBase::new(id, x, y, z, xa, ya, za);
        p.r_col = 1.0;
        p.g_col = 1.0;
        p.b_col = 1.0;
        p.sprite = Some(SpriteRef::Particle(ParticleSprite::Bubble));
        p.set_size(0.02, 0.02);
        p.size *= p.random.next_float() * 0.6 + 0.2;
        p.xd = xa * 0.2f32 as f64 + ((math_random() * 2.0 - 1.0) as f32 * 0.02) as f64;
        p.yd = ya * 0.2f32 as f64 + ((math_random() * 2.0 - 1.0) as f32 * 0.02) as f64;
        p.zd = za * 0.2f32 as f64 + ((math_random() * 2.0 - 1.0) as f32 * 0.02) as f64;
        p.lifetime = (8.0 / (math_random() * 0.8 + 0.2)) as i32;
        // It bursts: quickly.
        p.end_ticks = 2;
        Self { p }
    }
}

impl Particle for BubbleParticle {
    fn particle(&self) -> &ParticleBase {
        &self.p
    }

    fn particle_mut(&mut self) -> &mut ParticleBase {
        &mut self.p
    }

    fn tick(&mut self, level: &mut Level) {
        let p = &mut self.p;
        p.xo = p.x;
        p.yo = p.y;
        p.zo = p.z;
        p.yd += 0.002;
        let (xd, yd, zd) = (p.xd, p.yd, p.zd);
        particle_move(self, level, xd, yd, zd);
        let p = &mut self.p;
        p.xd *= 0.85f32 as f64;
        p.yd *= 0.85f32 as f64;
        p.zd *= 0.85f32 as f64;
        if *level.get_material(mth::floor_f64(p.x), mth::floor_f64(p.y), mth::floor_f64(p.z)) != material::WATER {
            p.remove();
        }
        let lifetime = p.lifetime;
        p.lifetime -= 1;
        if lifetime <= 0 {
            p.remove();
        }
    }

    fn kind_name(&self) -> String {
        "BubbleParticle".into()
    }
}
