//! A splash where something falls into water (Java: `client.particle.SplashParticle`): a water drop, a frame further
//! on, thrown the way it was going when it came across the surface.

use super::water_drop::{WaterDropParticle, water_drop_tick};
use super::{Particle, ParticleBase, SpriteRef};
use pc_core::EntityId;
use pc_render::particle::particle_sprites::ParticleSprite;
use pc_world::level::Level;
use std::ops::{Deref, DerefMut};

#[derive(Clone, Debug)]
pub struct SplashParticle {
    drop: WaterDropParticle,
}

impl Deref for SplashParticle {
    type Target = WaterDropParticle;
    fn deref(&self) -> &WaterDropParticle {
        &self.drop
    }
}

impl DerefMut for SplashParticle {
    fn deref_mut(&mut self) -> &mut WaterDropParticle {
        &mut self.drop
    }
}

crate::particle_entity!(SplashParticle);

impl SplashParticle {
    pub fn new(id: EntityId, x: f64, y: f64, z: f64, xa: f64, ya: f64, za: f64) -> Self {
        let mut drop = WaterDropParticle::new(id, x, y, z);
        drop.gravity = 0.04;
        drop.splash_frame += 1;
        // It can reach splash_4, which is blank in the default textures.
        drop.sprite = Some(SpriteRef::Particle(ParticleSprite::Splash(drop.splash_frame as u8)));
        if ya == 0.0 && (xa != 0.0 || za != 0.0) {
            drop.xd = xa;
            drop.yd = ya + 0.1;
            drop.zd = za;
        }
        Self { drop }
    }
}

impl Particle for SplashParticle {
    fn particle(&self) -> &ParticleBase {
        self.drop.particle()
    }

    fn particle_mut(&mut self) -> &mut ParticleBase {
        self.drop.particle_mut()
    }

    fn tick(&mut self, level: &mut Level) {
        water_drop_tick(self, level);
    }

    fn kind_name(&self) -> String {
        "SplashParticle".into()
    }
}
