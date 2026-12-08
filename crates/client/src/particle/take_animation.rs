//! An item flying to whoever picked it up (Java: `client.particle.TakeAnimationParticle`), over three ticks. It is
//! drawn with the entities, as the item entity itself, by the entities' renderers.
//!
//! Java's particle held the item entity, which the level had let go of. Here it holds the item's id: the level keeps
//! a removed entity findable in its grave for longer than the particle lives (`EntityArena::bury`).

use super::{Particle, ParticleBase, ParticleView};
use crate::{particle_deref, particle_entity};
use pc_core::{EntityId, mth};
use pc_render::entity::Frame;
use pc_render::gpu::RenderSystem;
use pc_render::light::WorldLight;
use pc_render::particle::EntityPainter;
use pc_render::tesselator::Tesselator;
use pc_render::textures::Textures;
use pc_world::entity::EntityBase;
use pc_world::level::{Level, LevelSource};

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

    /// How far along its way it is at the partial tick, 0 to 1, eased in (`time` in `render`).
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

    /// Drawn only with the entities' renderers ([`Particle::render_lit`]).
    fn render(&mut self, _t: &mut Tesselator, _view: &ParticleView<'_>, _a: f32) {}

    /// `render`: the item entity at [`Self::progress`] of the way from where it was taken to the taker at the partial
    /// tick, in the light there, through the entities' renderers. Without them, or once the item or its taker is not
    /// to be found, nothing is drawn.
    fn render_lit(
        &mut self,
        rs: &mut RenderSystem,
        textures: &mut Textures,
        t: &mut Tesselator,
        view: &ParticleView<'_>,
        a: f32,
        painter: Option<&mut EntityPainter<'_>>,
    ) {
        let Some(painter) = painter else { return };
        let level = view.level;
        let (Some(item), Some(target)) = (level.entities.get(self.item), level.entities.get(self.target)) else {
            return;
        };
        let time = self.progress(a) as f64;
        let (ib, tb, ad) = (item.base(), target.base(), a as f64);
        let (xo, yo, zo) = (ib.x, ib.y, ib.z);
        let xt = tb.x_old + (tb.x - tb.x_old) * ad;
        let yt = tb.y_old + (tb.y - tb.y_old) * ad + self.y_offs as f64;
        let zt = tb.z_old + (tb.z - tb.z_old) * ad;
        let mut xx = xo + (xt - xo) * time;
        let mut yy = yo + (yt - yo) * time;
        let mut zz = zo + (zt - zo) * time;
        let x_tile = mth::floor_f64(xx);
        let y_tile = mth::floor_f64(yy + (self.height_offset / 2.0) as f64);
        let z_tile = mth::floor_f64(zz);
        WorldLight::set_light(rs, level.get_light_color(x_tile, y_tile, z_tile, 0));
        xx -= view.x_off;
        yy -= view.y_off;
        zz -= view.z_off;
        rs.color(1.0, 1.0, 1.0, 1.0);
        let (font, light) = (painter.font, painter.light);
        let frame = &mut Frame { rs, textures, t, level, font, light, cover: None };
        // Java passed the place as floats.
        let (x, y, z) = (xx as f32 as f64, yy as f32 as f64, zz as f32 as f64);
        painter.entities.render_at(frame, item, x, y, z, ib.y_rot, a);
    }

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
