//! A drop a splash throws up, or that rain splashes up off the ground (Java: `client.particle.WaterDropParticle`): a
//! millimetre and a half across, which the air slows, and which soon soaks into what it lands on.

use super::{Particle, ParticleBase, SpriteRef, math_random, move_touching};
use crate::{particle_deref, particle_entity};
use pc_core::{EntityId, mth};
use pc_render::particle::particle_sprites::ParticleSprite;
use pc_world::block::liquid;
use pc_world::level::Level;

#[derive(Clone, Debug)]
pub struct WaterDropParticle {
    p: ParticleBase,
    /// Which of the splash frames this drop shows.
    pub(crate) splash_frame: i32,
}

particle_deref!(WaterDropParticle, p);
particle_entity!(WaterDropParticle);

impl WaterDropParticle {
    pub fn new(id: EntityId, x: f64, y: f64, z: f64) -> Self {
        let mut p = ParticleBase::new(id, x, y, z, 0.0, 0.0, 0.0);
        p.xd *= 0.3f32 as f64;
        p.yd = (math_random() as f32 * 0.2 + 0.1) as f64;
        p.zd *= 0.3f32 as f64;
        p.r_col = 1.0;
        p.g_col = 1.0;
        p.b_col = 1.0;
        let splash_frame = p.random.next_int_bounded(4);
        p.sprite = Some(SpriteRef::Particle(ParticleSprite::Splash(splash_frame as u8)));
        // Java sizes it without placing it again, so its box stays the particle's 0.2.
        p.set_size(0.01, 0.01);
        p.gravity = 0.06;
        p.lifetime = (8.0 / (math_random() * 0.8 + 0.2)) as i32;
        // The drops a splash throws up, a millimetre and a half across: the air slows them (drift).
        p.ball_of(1000.0, 0.0015);
        // Gone into the water or the ground quickly.
        p.end_ticks = 2;
        Self { p, splash_frame }
    }
}

/// `WaterDropParticle.tick`.
pub(crate) fn water_drop_tick<P: Particle>(this: &mut P, level: &mut Level) {
    let p = this.particle_mut();
    p.xo = p.x;
    p.yo = p.y;
    p.zo = p.z;
    p.yd -= p.gravity as f64;
    // It wets what it lands on, which holds it as it spreads (moveTouching), and soon soaks it up.
    move_touching(this, level);
    let p = this.particle_mut();
    let lifetime = p.lifetime;
    p.lifetime -= 1;
    if lifetime <= 0 {
        p.remove();
    }
    if p.on_ground && math_random() < 0.5 {
        p.remove();
    }
    let (bx, by, bz) = (mth::floor_f64(p.x), mth::floor_f64(p.y), mth::floor_f64(p.z));
    let m = level.get_material(bx, by, bz);
    if m.is_liquid() || m.is_solid() {
        let y0 = ((by + 1) as f32 - liquid::get_height(level.get_data(bx, by, bz))) as f64;
        if p.y < y0 {
            p.remove();
        }
    }
}

impl Particle for WaterDropParticle {
    fn particle(&self) -> &ParticleBase {
        &self.p
    }

    fn particle_mut(&mut self) -> &mut ParticleBase {
        &mut self.p
    }

    fn tick(&mut self, level: &mut Level) {
        water_drop_tick(self, level);
    }

    fn kind_name(&self) -> String {
        "WaterDropParticle".into()
    }
}
