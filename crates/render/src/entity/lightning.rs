//! `client.renderer.entity.LightningRenderer`: a lightning bolt, a jagged column of glowing strips with two forks, the
//! same shape for the same bolt every frame.

use super::{EntityContext, world_light};
use crate::gpu::Mode;
use pc_core::JavaRandom;
use pc_world::entity::Entity;
use pc_world::entity::lightning::Lightning;

/// `render`.
pub fn render(c: &mut EntityContext<'_>, e: &dyn Entity, x: f64, y: f64, z: f64) {
    let Some(lightning) = e.downcast_ref::<Lightning>() else { return };
    // The bolt shines by itself.
    let lit = world_light::suspend(c.rs);
    c.rs.disable_texture();
    c.rs.disable_lighting();
    c.rs.enable_blend();
    c.rs.blend_func_gl(770, 1);
    let mut x_offs = [0.0f64; 8];
    let mut z_offs = [0.0f64; 8];
    let mut x_off = 0.0f64;
    let mut z_off = 0.0f64;
    let mut random2 = JavaRandom::new(lightning.shape_seed);
    for i in (0..=7).rev() {
        x_offs[i] = x_off;
        z_offs[i] = z_off;
        x_off += (random2.next_int_bounded(11) - 5) as f64;
        z_off += (random2.next_int_bounded(11) - 5) as f64;
    }
    let t = &mut *c.t;
    for j in 0..4 {
        let mut random = JavaRandom::new(lightning.shape_seed);
        for k in 0..3 {
            let mut hs = 7;
            let mut ht = 0;
            if k > 0 {
                hs = 7 - k;
            }
            if k > 0 {
                ht = hs - 2;
            }
            let mut xo0 = x_offs[hs as usize] - x_off;
            let mut zo0 = z_offs[hs as usize] - z_off;
            let mut l = hs;
            while l >= ht {
                let xo1 = xo0;
                let zo1 = zo0;
                if k == 0 {
                    xo0 += (random.next_int_bounded(11) - 5) as f64;
                    zo0 += (random.next_int_bounded(11) - 5) as f64;
                } else {
                    xo0 += (random.next_int_bounded(31) - 15) as f64;
                    zo0 += (random.next_int_bounded(31) - 15) as f64;
                }
                t.begin_mode(Mode::TriangleStrip);
                let br = 0.5f32;
                t.color_fa(0.9 * br, 0.9 * br, 1.0 * br, 0.3);
                let mut rr1 = 0.1 + j as f64 * 0.2;
                if k == 0 {
                    rr1 *= l as f64 * 0.1 + 1.0;
                }
                let mut rr2 = 0.1 + j as f64 * 0.2;
                if k == 0 {
                    rr2 *= (l - 1) as f64 * 0.1 + 1.0;
                }
                for i in 0..5 {
                    let mut xx1 = x + 0.5 - rr1;
                    let mut zz1 = z + 0.5 - rr1;
                    if i == 1 || i == 2 {
                        xx1 += rr1 * 2.0;
                    }
                    if i == 2 || i == 3 {
                        zz1 += rr1 * 2.0;
                    }
                    let mut xx2 = x + 0.5 - rr2;
                    let mut zz2 = z + 0.5 - rr2;
                    if i == 1 || i == 2 {
                        xx2 += rr2 * 2.0;
                    }
                    if i == 2 || i == 3 {
                        zz2 += rr2 * 2.0;
                    }
                    t.vertex(xx2 + xo0, y + (l * 16) as f64, zz2 + zo0);
                    t.vertex(xx1 + xo1, y + ((l + 1) * 16) as f64, zz1 + zo1);
                }
                t.end(c.rs);
                l -= 1;
            }
        }
    }
    c.rs.disable_blend();
    c.rs.enable_lighting();
    c.rs.enable_texture();
    world_light::resume(c.rs, lit);
}
