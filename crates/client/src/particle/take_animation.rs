//! An item flying to whoever picked it up (Java: `client.particle.TakeAnimationParticle`), over three ticks. It is
//! drawn with the entities, as the item entity itself, by the entity renderer (WP17).

use super::{Particle, ParticleBase, ParticleView};
use crate::{particle_deref, particle_entity};
use pc_core::EntityId;
use pc_render::tesselator::Tesselator;
use pc_world::entity::EntityBase;
use pc_world::level::Level;

#[derive(Clone, Debug)]
pub struct TakeAnimationParticle {
    p: ParticleBase,
    /// The item entity taken, and who took it: Java held the entities, here their ids.
    pub item: EntityId,
    pub target: EntityId,
    life: i32,
    life_time: i32,
    /// How far above the taker's feet the item goes to.
    pub y_offs: f32,
}

particle_deref!(TakeAnimationParticle, p);
particle_entity!(TakeAnimationParticle);

impl TakeAnimationParticle {
    /// The item entity `item` (as it is when taken) flying to `target`.
    pub fn new(id: EntityId, item: &EntityBase, target: EntityId, y_offs: f32) -> Self {
        let mut p = ParticleBase::new(id, item.x, item.y, item.z, item.xd, item.yd, item.zd);
        // At its end it is where the player takes it in.
        p.end_ticks = 0;
        Self { p, item: item.id, target, life: 0, life_time: 3, y_offs }
    }

    /// How far along its way it is at the partial tick, 0 to 1, eased in (`time` in `render`): WP17 draws the item
    /// entity there, between where it was taken and the taker at the partial tick, lit where it is.
    pub fn progress(&self, a: f32) -> f32 {
        let time = (self.life as f32 + a) / self.life_time as f32;
        time * time
    }
}

impl Particle for TakeAnimationParticle {
    fn particle(&self) -> &ParticleBase {
        &self.p
    }

    fn particle_mut(&mut self) -> &mut ParticleBase {
        &mut self.p
    }

    /// WP17: draws the item entity at `progress(a)` of the way from where it was to the taker, through the entity
    /// renderer, in the light there (`EntityRenderDispatcher.render`). Until then nothing is drawn.
    fn render(&mut self, _t: &mut Tesselator, _view: &ParticleView<'_>, _a: f32) {}

    fn tick(&mut self, _level: &mut Level) {
        self.life += 1;
        if self.life == self.life_time {
            self.p.remove();
        }
    }

    fn get_particle_texture(&self) -> i32 {
        3
    }

    fn kind_name(&self) -> String {
        "TakeAnimationParticle".into()
    }
}
