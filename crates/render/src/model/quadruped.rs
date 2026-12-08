//! Four-legged mobs' model: a head, a body and four legs (Java: `client.model.QuadrupedModel`). The pig's, the
//! sheep's and the cow's build on it.

use super::{Cube, Model, ModelBase, ModelBuffer, Pose};
use pc_core::mth;

/// Degrees per radian in float, as the Java divided by it.
pub(crate) const DEG: f32 = 180.0 / std::f32::consts::PI;

#[derive(Clone, Debug)]
pub struct QuadrupedModel {
    pub base: ModelBase,
    pub head: Cube,
    pub body: Cube,
    pub leg0: Cube,
    pub leg1: Cube,
    pub leg2: Cube,
    pub leg3: Cube,
}

impl QuadrupedModel {
    /// Legs `leg_size` pixels long; every box grown by `g`.
    pub fn new(leg_size: i32, g: f32) -> Self {
        let mut head = Cube::new(0, 0);
        head.add_box(-4.0, -4.0, -8.0, 8, 8, 8, g);
        head.set_pos(0.0, (18 - leg_size) as f32, -6.0);
        let mut body = Cube::new(28, 8);
        body.add_box(-5.0, -10.0, -7.0, 10, 16, 8, g);
        body.set_pos(0.0, (17 - leg_size) as f32, 2.0);
        let leg = |x: f32, z: f32| {
            let mut leg = Cube::new(0, 16);
            leg.add_box(-2.0, 0.0, -2.0, 4, leg_size, 4, g);
            leg.set_pos(x, (24 - leg_size) as f32, z);
            leg
        };
        Self {
            base: ModelBase::default(),
            head,
            body,
            leg0: leg(-3.0, 7.0),
            leg1: leg(3.0, 7.0),
            leg2: leg(-3.0, -5.0),
            leg3: leg(3.0, -5.0),
        }
    }

    /// The six parts, posed as they are.
    pub fn render_parts(&mut self, out: &mut ModelBuffer, scale: f32) {
        self.head.render(scale, out);
        self.body.render(scale, out);
        self.leg0.render(scale, out);
        self.leg1.render(scale, out);
        self.leg2.render(scale, out);
        self.leg3.render(scale, out);
    }

    pub fn pose(&mut self, p: &Pose) {
        self.head.x_rot = p.x_rot / DEG;
        self.head.y_rot = p.y_rot / DEG;
        self.body.x_rot = std::f32::consts::FRAC_PI_2;
        self.leg0.x_rot = mth::cos(p.time * 0.6662) * 1.4 * p.r;
        self.leg1.x_rot = mth::cos(p.time * 0.6662 + std::f32::consts::PI) * 1.4 * p.r;
        self.leg2.x_rot = mth::cos(p.time * 0.6662 + std::f32::consts::PI) * 1.4 * p.r;
        self.leg3.x_rot = mth::cos(p.time * 0.6662) * 1.4 * p.r;
    }
}

impl Model for QuadrupedModel {
    fn base(&self) -> &ModelBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut ModelBase {
        &mut self.base
    }

    fn render(&mut self, out: &mut ModelBuffer, pose: &Pose) {
        self.setup_anim(pose);
        self.render_parts(out, pose.scale);
    }

    fn setup_anim(&mut self, pose: &Pose) {
        self.pose(pose);
    }
}
