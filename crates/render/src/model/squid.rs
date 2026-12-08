//! The squid's model: a body and eight tentacles round it (Java: `client.model.SquidModel`). `bob` is how far the
//! tentacles are spread.

use super::{Cube, Model, ModelBase, ModelBuffer, Pose};
use pc_core::java;
use std::f64::consts::PI;

#[derive(Clone, Debug)]
pub struct SquidModel {
    pub base: ModelBase,
    pub body: Cube,
    pub tentacles: [Cube; 8],
}

impl Default for SquidModel {
    fn default() -> Self {
        Self::new()
    }
}

impl SquidModel {
    pub fn new() -> Self {
        let yoffs = -16;
        let mut body = Cube::new(0, 0);
        body.add_box(-6.0, -8.0, -6.0, 12, 16, 12, 0.0);
        body.y += (24 + yoffs) as f32;
        let n = 8;
        let tentacles = std::array::from_fn(|i| {
            let mut t = Cube::new(48, 0);
            let mut angle = i as f64 * PI * 2.0 / n as f64;
            let xo = java::cos(angle) as f32 * 5.0;
            let yo = java::sin(angle) as f32 * 5.0;
            t.add_box(-1.0, 0.0, -1.0, 2, 18, 2, 0.0);
            t.x = xo;
            t.z = yo;
            t.y = (31 + yoffs) as f32;
            angle = i as f64 * PI * -2.0 / n as f64 + PI / 2.0;
            t.y_rot = angle as f32;
            t
        });
        Self { base: ModelBase::default(), body, tentacles }
    }
}

impl Model for SquidModel {
    fn base(&self) -> &ModelBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut ModelBase {
        &mut self.base
    }

    fn render(&mut self, out: &mut ModelBuffer, pose: &Pose) {
        self.setup_anim(pose);
        self.body.render(pose.scale, out);
        for t in &mut self.tentacles {
            t.render(pose.scale, out);
        }
    }

    fn setup_anim(&mut self, p: &Pose) {
        for t in &mut self.tentacles {
            t.x_rot = p.bob;
        }
    }
}
