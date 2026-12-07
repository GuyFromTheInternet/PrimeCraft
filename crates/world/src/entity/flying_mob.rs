//! `world.entity.FlyingMob`: a mob that flies (the ghast). It takes no fall damage, never climbs, and its travel has
//! no gravity. The class is folded into [`crate::entity::EntityKind::is_flying_mob`] and these functions.

use super::entity::entity_is_in_lava;
use super::mob::{Mob, mob_walk_anim};
use crate::block::blocks;
use crate::level::Level;
use pc_core::mth;

/// `FlyingMob.travel`.
pub fn flying_mob_travel(m: &mut dyn Mob, level: &mut Level, xa: f32, ya: f32) {
    if m.is_was_in_water(level) {
        m.base_mut().move_relative(xa, ya, 0.02);
        let (xd, yd, zd) = (m.base().xd, m.base().yd, m.base().zd);
        m.move_(level, xd, yd, zd);
        let b = m.base_mut();
        b.xd *= 0.8f32 as f64;
        b.yd *= 0.8f32 as f64;
        b.zd *= 0.8f32 as f64;
    } else if entity_is_in_lava(m.base(), level) {
        m.base_mut().move_relative(xa, ya, 0.02);
        let (xd, yd, zd) = (m.base().xd, m.base().yd, m.base().zd);
        m.move_(level, xd, yd, zd);
        let b = m.base_mut();
        b.xd *= 0.5;
        b.yd *= 0.5;
        b.zd *= 0.5;
    } else {
        let ground = |m: &dyn Mob, level: &Level| {
            let b = m.base();
            let mut friction = 0.54600006f32;
            let t = level.get_tile(mth::floor_f64(b.x), mth::floor_f64(b.bb.y0) - 1, mth::floor_f64(b.z));
            if t > 0 {
                if let Some(block) = blocks().get(t) {
                    friction = block.props().friction * 0.91;
                }
            }
            friction
        };
        let mut friction = 0.91f32;
        if m.base().on_ground {
            friction = ground(m, level);
        }
        let friction2 = 0.16277136 / (friction * friction * friction);
        let speed = if m.base().on_ground { 0.1 * friction2 } else { 0.02 };
        m.base_mut().move_relative(xa, ya, speed);
        friction = 0.91;
        if m.base().on_ground {
            friction = ground(m, level);
        }
        let (xd, yd, zd) = (m.base().xd, m.base().yd, m.base().zd);
        m.move_(level, xd, yd, zd);
        let b = m.base_mut();
        b.xd *= friction as f64;
        b.yd *= friction as f64;
        b.zd *= friction as f64;
    }
    mob_walk_anim(m.mob_mut());
}
