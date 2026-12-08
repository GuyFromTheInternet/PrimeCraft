//! The creeper's model (Java: `client.model.CreeperModel`). Grown by 2, it is the charged creeper's crackling shell.

use super::quadruped::DEG;
use super::{Cube, Model, ModelBase, ModelBuffer, Pose};
use pc_core::mth;

#[derive(Clone, Debug)]
pub struct CreeperModel {
    pub base: ModelBase,
    pub head: Cube,
    /// Made, as the Java made it, and never drawn.
    pub hair: Cube,
    pub body: Cube,
    pub leg0: Cube,
    pub leg1: Cube,
    pub leg2: Cube,
    pub leg3: Cube,
}

impl Default for CreeperModel {
    fn default() -> Self {
        Self::new(0.0)
    }
}

impl CreeperModel {
    pub fn new(g: f32) -> Self {
        let yo = 4.0;
        let mut head = Cube::new(0, 0);
        head.add_box(-4.0, -8.0, -4.0, 8, 8, 8, g);
        head.set_pos(0.0, yo, 0.0);
        let mut hair = Cube::new(32, 0);
        hair.add_box(-4.0, -8.0, -4.0, 8, 8, 8, g + 0.5);
        hair.set_pos(0.0, yo, 0.0);
        let mut body = Cube::new(16, 16);
        body.add_box(-4.0, 0.0, -2.0, 8, 12, 4, g);
        body.set_pos(0.0, yo, 0.0);
        let leg = |x: f32, z: f32| {
            let mut leg = Cube::new(0, 16);
            leg.add_box(-2.0, 0.0, -2.0, 4, 6, 4, g);
            leg.set_pos(x, 12.0 + yo, z);
            leg
        };
        Self {
            base: ModelBase::default(),
            head,
            hair,
            body,
            leg0: leg(-2.0, 4.0),
            leg1: leg(2.0, 4.0),
            leg2: leg(-2.0, -4.0),
            leg3: leg(2.0, -4.0),
        }
    }
}

impl Model for CreeperModel {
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
        self.body.render(s, out);
        self.leg0.render(s, out);
        self.leg1.render(s, out);
        self.leg2.render(s, out);
        self.leg3.render(s, out);
    }

    fn setup_anim(&mut self, p: &Pose) {
        let pi = std::f32::consts::PI;
        self.head.y_rot = p.y_rot / DEG;
        self.head.x_rot = p.x_rot / DEG;
        self.leg0.x_rot = mth::cos(p.time * 0.6662) * 1.4 * p.r;
        self.leg1.x_rot = mth::cos(p.time * 0.6662 + pi) * 1.4 * p.r;
        self.leg2.x_rot = mth::cos(p.time * 0.6662 + pi) * 1.4 * p.r;
        self.leg3.x_rot = mth::cos(p.time * 0.6662) * 1.4 * p.r;
    }
}
