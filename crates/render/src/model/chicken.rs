//! The chicken's model (Java: `client.model.ChickenModel`). `bob` is how far its wings are flapped out.

use super::quadruped::DEG;
use super::{Cube, Model, ModelBase, ModelBuffer, Pose};
use pc_core::mth;

#[derive(Clone, Debug)]
pub struct ChickenModel {
    pub base: ModelBase,
    pub head: Cube,
    pub body: Cube,
    pub leg0: Cube,
    pub leg1: Cube,
    pub wing0: Cube,
    pub wing1: Cube,
    pub beak: Cube,
    pub red_thing: Cube,
}

impl Default for ChickenModel {
    fn default() -> Self {
        Self::new()
    }
}

impl ChickenModel {
    pub fn new() -> Self {
        let yo = 16.0;
        let part = |u: i32, v: i32, b: (f32, f32, f32, i32, i32, i32), pos: (f32, f32, f32)| {
            let mut c = Cube::new(u, v);
            c.add_box(b.0, b.1, b.2, b.3, b.4, b.5, 0.0);
            c.set_pos(pos.0, pos.1, pos.2);
            c
        };
        Self {
            base: ModelBase::default(),
            head: part(0, 0, (-2.0, -6.0, -2.0, 4, 6, 3), (0.0, -1.0 + yo, -4.0)),
            beak: part(14, 0, (-2.0, -4.0, -4.0, 4, 2, 2), (0.0, -1.0 + yo, -4.0)),
            red_thing: part(14, 4, (-1.0, -2.0, -3.0, 2, 2, 2), (0.0, -1.0 + yo, -4.0)),
            body: part(0, 9, (-3.0, -4.0, -3.0, 6, 8, 6), (0.0, yo, 0.0)),
            leg0: part(26, 0, (-1.0, 0.0, -3.0, 3, 5, 3), (-2.0, 3.0 + yo, 1.0)),
            leg1: part(26, 0, (-1.0, 0.0, -3.0, 3, 5, 3), (1.0, 3.0 + yo, 1.0)),
            wing0: part(24, 13, (0.0, 0.0, -3.0, 1, 4, 6), (-4.0, -3.0 + yo, 0.0)),
            wing1: part(24, 13, (-1.0, 0.0, -3.0, 1, 4, 6), (4.0, -3.0 + yo, 0.0)),
        }
    }
}

impl Model for ChickenModel {
    fn base(&self) -> &ModelBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut ModelBase {
        &mut self.base
    }

    fn render(&mut self, out: &mut ModelBuffer, pose: &Pose) {
        self.setup_anim(pose);
        let s = pose.scale;
        self.head.render(s, out);
        self.beak.render(s, out);
        self.red_thing.render(s, out);
        self.body.render(s, out);
        self.leg0.render(s, out);
        self.leg1.render(s, out);
        self.wing0.render(s, out);
        self.wing1.render(s, out);
    }

    fn setup_anim(&mut self, p: &Pose) {
        self.head.x_rot = -(p.x_rot / DEG);
        self.head.y_rot = p.y_rot / DEG;
        self.beak.x_rot = self.head.x_rot;
        self.beak.y_rot = self.head.y_rot;
        self.red_thing.x_rot = self.head.x_rot;
        self.red_thing.y_rot = self.head.y_rot;
        self.body.x_rot = (std::f64::consts::PI / 2.0) as f32;
        self.leg0.x_rot = mth::cos(p.time * 0.6662) * 1.4 * p.r;
        self.leg1.x_rot = mth::cos(p.time * 0.6662 + std::f32::consts::PI) * 1.4 * p.r;
        self.wing0.z_rot = p.bob;
        self.wing1.z_rot = -p.bob;
    }
}
