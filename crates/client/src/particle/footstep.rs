//! A footprint on the ground (Java: `client.particle.FootstepParticle`), fading over ten seconds. It is drawn with the
//! entities, by itself, with its own texture.

use super::{Particle, ParticleBase, ParticleView};
use crate::{particle_deref, particle_entity};
use pc_core::{EntityId, mth};
use pc_render::gpu::{BlendFunc, RenderSystem};
use pc_render::tesselator::Tesselator;
use pc_render::textures::Textures;
use pc_world::level::Level;
use pc_world::level::LevelSource;

#[derive(Clone, Debug)]
pub struct FootstepParticle {
    p: ParticleBase,
    step_age: i32,
    step_lifetime: i32,
}

particle_deref!(FootstepParticle, p);
particle_entity!(FootstepParticle);

impl FootstepParticle {
    pub fn new(id: EntityId, x: f64, y: f64, z: f64) -> Self {
        let mut p = ParticleBase::new(id, x, y, z, 0.0, 0.0, 0.0);
        p.xd = 0.0;
        p.yd = 0.0;
        p.zd = 0.0;
        // It has faded out by its end.
        p.end_ticks = 0;
        Self { p, step_age: 0, step_lifetime: 200 }
    }
}

impl Particle for FootstepParticle {
    fn particle(&self) -> &ParticleBase {
        &self.p
    }

    fn particle_mut(&mut self) -> &mut ParticleBase {
        &mut self.p
    }

    fn render_lit(
        &mut self,
        rs: &mut RenderSystem,
        textures: &mut Textures,
        t: &mut Tesselator,
        view: &ParticleView<'_>,
        a: f32,
        _painter: Option<&mut pc_render::particle::EntityPainter<'_>>,
    ) {
        let mut time = (self.step_age as f32 + a) / self.step_lifetime as f32;
        time *= time;
        let mut alpha = 2.0 - time * 2.0;
        if alpha > 1.0 {
            alpha = 1.0;
        }
        alpha *= 0.2;
        rs.disable_lighting();
        let r = 0.125f32;
        let xx = (self.p.x - view.x_off) as f32;
        let y = (self.p.y - view.y_off) as f32;
        let zz = (self.p.z - view.z_off) as f32;
        let level: &Level = view.level;
        let light =
            level.get_light_color(mth::floor_f64(self.p.x), mth::floor_f64(self.p.y), mth::floor_f64(self.p.z), 0);
        let texture = textures.load_texture("misc/footprint");
        textures.bind(rs, texture);
        rs.enable_blend();
        rs.blend_func(BlendFunc::ALPHA);
        t.begin();
        t.tex2(light);
        t.color_fa(1.0, 1.0, 1.0, alpha);
        t.vertex_uv((xx - r) as f64, y as f64, (zz + r) as f64, 0.0, 1.0);
        t.vertex_uv((xx + r) as f64, y as f64, (zz + r) as f64, 1.0, 1.0);
        t.vertex_uv((xx + r) as f64, y as f64, (zz - r) as f64, 1.0, 0.0);
        t.vertex_uv((xx - r) as f64, y as f64, (zz - r) as f64, 0.0, 0.0);
        t.end(rs);
        rs.disable_blend();
        rs.enable_lighting();
    }

    fn tick(&mut self, _level: &mut Level) {
        self.step_age += 1;
        if self.step_age == self.step_lifetime {
            self.p.remove();
        }
    }

    fn get_particle_texture(&self) -> i32 {
        3
    }

    fn kind_name(&self) -> String {
        "FootstepParticle".into()
    }
}
