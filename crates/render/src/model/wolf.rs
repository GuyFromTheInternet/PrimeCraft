//! The wolf's model (Java: `client.model.WolfModel`). Its head, ears, nose and tail roll when it tilts its head or
//! shakes itself dry, so they are drawn with [`Cube::render_rollable`].

use super::quadruped::DEG;
use super::{Cube, Model, ModelBase, ModelBuffer, Pose};
use pc_core::mth;
use pc_world::entity::Entity;
use pc_world::entity::animal::wolf::Wolf;
use std::f64::consts::PI;

#[derive(Clone, Debug)]
pub struct WolfModel {
    pub base: ModelBase,
    pub head: Cube,
    pub body: Cube,
    pub leg0: Cube,
    pub leg1: Cube,
    pub leg2: Cube,
    pub leg3: Cube,
    pub ear1: Cube,
    pub ear2: Cube,
    pub nose: Cube,
    pub tail: Cube,
    pub mane: Cube,
}

impl Default for WolfModel {
    fn default() -> Self {
        Self::new()
    }
}

impl WolfModel {
    pub fn new() -> Self {
        let g = 0.0;
        let y = 13.5;
        let part = |u: i32, v: i32, b: (f32, f32, f32, i32, i32, i32), pos: (f32, f32, f32)| {
            let mut c = Cube::new(u, v);
            c.add_box(b.0, b.1, b.2, b.3, b.4, b.5, g);
            c.set_pos(pos.0, pos.1, pos.2);
            c
        };
        Self {
            base: ModelBase::default(),
            head: part(0, 0, (-3.0, -3.0, -2.0, 6, 6, 4), (-1.0, y, -7.0)),
            body: part(18, 14, (-4.0, -2.0, -3.0, 6, 9, 6), (0.0, 14.0, 2.0)),
            mane: part(21, 0, (-4.0, -3.0, -3.0, 8, 6, 7), (-1.0, 14.0, 2.0)),
            leg0: part(0, 18, (-1.0, 0.0, -1.0, 2, 8, 2), (-2.5, 16.0, 7.0)),
            leg1: part(0, 18, (-1.0, 0.0, -1.0, 2, 8, 2), (0.5, 16.0, 7.0)),
            leg2: part(0, 18, (-1.0, 0.0, -1.0, 2, 8, 2), (-2.5, 16.0, -4.0)),
            leg3: part(0, 18, (-1.0, 0.0, -1.0, 2, 8, 2), (0.5, 16.0, -4.0)),
            tail: part(9, 18, (-1.0, 0.0, -1.0, 2, 8, 2), (-1.0, 12.0, 8.0)),
            ear1: part(16, 14, (-3.0, -5.0, 0.0, 2, 2, 1), (-1.0, y, -7.0)),
            ear2: part(16, 14, (1.0, -5.0, 0.0, 2, 2, 1), (-1.0, y, -7.0)),
            nose: part(0, 10, (-2.0, 0.0, -5.0, 3, 3, 4), (-0.5, y, -7.0)),
        }
    }

    /// Poses the wolf from its state: sitting or standing, angry, its head's tilt and its shaking.
    pub fn prepare(&mut self, wolf: &Wolf, time: f32, r: f32, a: f32) {
        let pi = std::f32::consts::PI;
        if wolf.is_angry() {
            self.tail.y_rot = 0.0;
        } else {
            self.tail.y_rot = mth::cos(time * 0.6662) * 1.4 * r;
        }
        if wolf.is_sitting() {
            self.mane.set_pos(-1.0, 16.0, -3.0);
            self.mane.x_rot = (PI * 2.0 / 5.0) as f32;
            self.mane.y_rot = 0.0;
            self.body.set_pos(0.0, 18.0, 0.0);
            self.body.x_rot = (PI / 4.0) as f32;
            self.tail.set_pos(-1.0, 21.0, 6.0);
            self.leg0.set_pos(-2.5, 22.0, 2.0);
            self.leg0.x_rot = (PI * 3.0 / 2.0) as f32;
            self.leg1.set_pos(0.5, 22.0, 2.0);
            self.leg1.x_rot = (PI * 3.0 / 2.0) as f32;
            self.leg2.x_rot = 5.811947;
            self.leg2.set_pos(-2.49, 17.0, -4.0);
            self.leg3.x_rot = 5.811947;
            self.leg3.set_pos(0.51, 17.0, -4.0);
        } else {
            self.body.set_pos(0.0, 14.0, 2.0);
            self.body.x_rot = (PI / 2.0) as f32;
            self.mane.set_pos(-1.0, 14.0, -3.0);
            self.mane.x_rot = self.body.x_rot;
            self.tail.set_pos(-1.0, 12.0, 8.0);
            self.leg0.set_pos(-2.5, 16.0, 7.0);
            self.leg1.set_pos(0.5, 16.0, 7.0);
            self.leg2.set_pos(-2.5, 16.0, -4.0);
            self.leg3.set_pos(0.5, 16.0, -4.0);
            self.leg0.x_rot = mth::cos(time * 0.6662) * 1.4 * r;
            self.leg1.x_rot = mth::cos(time * 0.6662 + pi) * 1.4 * r;
            self.leg2.x_rot = mth::cos(time * 0.6662 + pi) * 1.4 * r;
            self.leg3.x_rot = mth::cos(time * 0.6662) * 1.4 * r;
        }
        let z_rot = wolf.get_head_tilt(a) + wolf.get_shake_angle(a, 0.0);
        self.head.z_rot = z_rot;
        self.ear1.z_rot = z_rot;
        self.ear2.z_rot = z_rot;
        self.nose.z_rot = z_rot;
        self.mane.z_rot = wolf.get_shake_angle(a, -0.08);
        self.body.z_rot = wolf.get_shake_angle(a, -0.16);
        self.tail.z_rot = wolf.get_shake_angle(a, -0.2);
    }
}

impl Model for WolfModel {
    fn base(&self) -> &ModelBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut ModelBase {
        &mut self.base
    }

    fn render(&mut self, out: &mut ModelBuffer, pose: &Pose) {
        self.setup_anim(pose);
        let s = pose.scale;
        self.head.render_rollable(s, out);
        self.body.render(s, out);
        self.leg0.render(s, out);
        self.leg1.render(s, out);
        self.leg2.render(s, out);
        self.leg3.render(s, out);
        self.ear1.render_rollable(s, out);
        self.ear2.render_rollable(s, out);
        self.nose.render_rollable(s, out);
        self.tail.render_rollable(s, out);
        self.mane.render(s, out);
    }

    fn setup_anim(&mut self, p: &Pose) {
        self.head.x_rot = p.x_rot / DEG;
        self.head.y_rot = p.y_rot / DEG;
        self.ear1.y_rot = self.head.y_rot;
        self.ear1.x_rot = self.head.x_rot;
        self.ear2.y_rot = self.head.y_rot;
        self.ear2.x_rot = self.head.x_rot;
        self.nose.y_rot = self.head.y_rot;
        self.nose.x_rot = self.head.x_rot;
        self.tail.x_rot = p.bob;
    }

    fn prepare_mob_model(&mut self, mob: &dyn Entity, time: f32, r: f32, a: f32) {
        if let Some(wolf) = mob.downcast_ref::<Wolf>() {
            self.prepare(wolf, time, r, a);
        }
    }
}
