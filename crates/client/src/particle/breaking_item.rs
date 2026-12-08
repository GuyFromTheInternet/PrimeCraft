//! A bit of a broken item (Java: `client.particle.BreakingItemParticle`): the poof of a snowball or a slimeball, a
//! random quarter of the item's texture each way, a piece of what the item is made of.

use super::{Particle, ParticleBase, SpriteRef, interpolated, quad, use_light};
use crate::{particle_deref, particle_entity};
use pc_core::EntityId;
use pc_render::tesselator::Tesselator;
use pc_world::block::blocks;
use pc_world::ids::{block, item};
use pc_world::item::items;

#[derive(Clone, Debug)]
pub struct BreakingItemParticle {
    p: ParticleBase,
}

particle_deref!(BreakingItemParticle, p);
particle_entity!(BreakingItemParticle);

impl BreakingItemParticle {
    /// A bit of the item `item_id`: "snowballpoof" is the snowball, "slime" the slimeball.
    pub fn new(id: EntityId, x: f64, y: f64, z: f64, item_id: i32) -> Self {
        let mut p = ParticleBase::new(id, x, y, z, 0.0, 0.0, 0.0);
        p.sprite = items().get(item_id).map(|i| SpriteRef::Item(i.get_icon(0).name));
        p.r_col = 1.0;
        p.g_col = 1.0;
        p.b_col = 1.0;
        p.gravity = blocks().block(block::SNOW).props().gravity;
        p.size /= 2.0;
        // A piece of what the item is made of, as big as it is drawn (see TerrainParticle's weigh): a snowball of
        // snow packed hard, which does not bounce; a slimeball of slime, about as dense as water and springy as
        // rubber; the rest firm, as wood or bone.
        let side = 0.2 * p.size;
        let density = match item_id {
            item::SNOW_BALL => 350.0,
            item::SLIME_BALL => 1100.0,
            _ => 1000.0,
        };
        p.chunk_of(density, side);
        p.bounce = match item_id {
            item::SNOW_BALL => 0.02,
            item::SLIME_BALL => 0.7,
            _ => 0.3,
        };
        p.end_ticks = 4;
        Self { p }
    }
}

impl Particle for BreakingItemParticle {
    fn particle(&self) -> &ParticleBase {
        &self.p
    }

    fn particle_mut(&mut self) -> &mut ParticleBase {
        &mut self.p
    }

    fn get_particle_texture(&self) -> i32 {
        2
    }

    fn render(&mut self, t: &mut Tesselator, view: &super::ParticleView<'_>, a: f32) {
        let p = &self.p;
        let Some(icon) = p.sprite.as_ref().and_then(|s| view.icon(s)) else { return };
        // A random quarter of the item texture each way.
        let u0 = icon.get_u((p.uo * 4.0) as f64);
        let u1 = icon.get_u((p.uo * 4.0 + 3.996) as f64);
        let v0 = icon.get_v((p.vo * 4.0) as f64);
        let v1 = icon.get_v((p.vo * 4.0 + 3.996) as f64);
        let r = 0.1 * p.size * self.shrink(a);
        let (x, y, z) = interpolated(p, view, a);
        use_light(self, t, view.level, a);
        t.color_f(p.r_col, p.g_col, p.b_col);
        quad(t, view, x, y, z, r, u0, u1, v0, v1);
    }

    fn kind_name(&self) -> String {
        "BreakingItemParticle".into()
    }
}
