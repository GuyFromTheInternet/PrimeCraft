//! `client.renderer.entity.MinecartRenderer`: a minecart, following the slope of its rails, rocking when hit, with a
//! chest or a furnace in it.

use super::{EntityContext, world_light};
use crate::model::{MinecartModel, Model, ModelBuffer, Pose};
use pc_core::mth;
use pc_world::block::blocks;
use pc_world::entity::Entity;
use pc_world::entity::item::Minecart;
use pc_world::ids::block as ids;

pub struct MinecartRenderer {
    model: MinecartModel,
    out: ModelBuffer,
}

impl Default for MinecartRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl MinecartRenderer {
    pub fn new() -> Self {
        Self { model: MinecartModel::new(), out: ModelBuffer::new() }
    }

    /// `render`.
    #[allow(clippy::too_many_arguments)]
    pub fn render(&mut self, c: &mut EntityContext<'_>, e: &dyn Entity, x: f64, y: f64, z: f64, rot: f32, a: f32) {
        let Some(cart) = e.downcast_ref::<Minecart>() else { return };
        let (mut x, mut y, mut z, mut rot) = (x, y, z, rot);
        let b = e.base();
        c.rs.push_matrix();
        let ad = a as f64;
        let xx = b.x_old + (b.x - b.x_old) * ad;
        let yy = b.y_old + (b.y - b.y_old) * ad;
        let zz = b.z_old + (b.z - b.z_old) * ad;
        let r = 0.3f32 as f64;
        let p = cart.get_pos(c.level, xx, yy, zz);
        let mut x_rot = b.x_rot_o + (b.x_rot - b.x_rot_o) * a;
        if let Some(p) = p {
            let p0 = cart.get_pos_offs(c.level, xx, yy, zz, r).unwrap_or(p);
            let p1 = cart.get_pos_offs(c.level, xx, yy, zz, -r).unwrap_or(p);
            x += p.x - xx;
            y += (p0.y + p1.y) / 2.0 - yy;
            z += p.z - zz;
            let mut dir = p1.add(-p0.x, -p0.y, -p0.z);
            if dir.length() != 0.0 {
                dir = dir.normalize();
                rot = (dir.z.atan2(dir.x) * 180.0 / std::f64::consts::PI) as f32;
                x_rot = (dir.y.atan() * 73.0) as f32;
            }
        }
        c.rs.translate(x as f32, y as f32, z as f32);
        c.rs.rotate(180.0 - rot, 0.0, 1.0, 0.0);
        c.rs.rotate(-x_rot, 0.0, 0.0, 1.0);
        let hurt = cart.hurt_time as f32 - a;
        let mut dmg = cart.damage as f32 - a;
        if dmg < 0.0 {
            dmg = 0.0;
        }
        if hurt > 0.0 {
            c.rs.rotate(mth::sin(hurt) * hurt * dmg / 10.0 * cart.hurt_dir as f32, 1.0, 0.0, 0.0);
        }
        if cart.type_ != 0 {
            c.bind_block_atlas();
            let ss = 0.75f32;
            c.rs.scale(ss, ss, ss);
            c.rs.translate(0.0, 0.3125, 0.0);
            c.rs.rotate(90.0, 0.0, 1.0, 0.0);
            world_light::for_entity(c.rs, e, c.level);
            if cart.type_ == 1 {
                c.render_tile(blocks().block(ids::CHEST), 0);
            } else if cart.type_ == 2 {
                c.render_tile(blocks().block(ids::FURNACE), 0);
            }
            c.rs.rotate(-90.0, 0.0, 1.0, 0.0);
            c.rs.translate(0.0, -0.3125, 0.0);
            c.rs.scale(1.0 / ss, 1.0 / ss, 1.0 / ss);
        }
        c.bind_texture("/item/cart.png");
        c.rs.scale(-1.0, -1.0, 1.0);
        let pose = Pose { time: 0.0, r: 0.0, bob: -0.1, y_rot: 0.0, x_rot: 0.0, scale: 0.0625 };
        self.model.render(&mut self.out, &pose);
        self.out.draw(c.rs);
        c.rs.pop_matrix();
    }
}
