//! The ghast's model: a cube with nine tentacles, their lengths from a fixed seed (Java: `client.model.GhastModel`).

use super::{Cube, Model, ModelBase, ModelBuffer, Pose};
use pc_core::JavaRandom;
use pc_core::mth;

#[derive(Clone, Debug)]
pub struct GhastModel {
    pub base: ModelBase,
    pub body: Cube,
    pub tentacles: [Cube; 9],
}

impl Default for GhastModel {
    fn default() -> Self {
        Self::new()
    }
}

impl GhastModel {
    pub fn new() -> Self {
        let yoffs = -16;
        let mut body = Cube::new(0, 0);
        body.add_box(-8.0, -8.0, -8.0, 16, 16, 16, 0.0);
        body.y += (24 + yoffs) as f32;
        let mut random = JavaRandom::new(1660);
        let tentacles = std::array::from_fn(|i| {
            let i = i as i32;
            let mut t = Cube::new(0, 0);
            let xo = (((i % 3) as f32 - (i / 3 % 2) as f32 * 0.5 + 0.25) / 2.0 * 2.0 - 1.0) * 5.0;
            let yo = ((i / 3) as f32 / 2.0 * 2.0 - 1.0) * 5.0;
            let len = random.next_int_bounded(7) + 8;
            t.add_box(-1.0, 0.0, -1.0, 2, len, 2, 0.0);
            t.x = xo;
            t.z = yo;
            t.y = (31 + yoffs) as f32;
            t
        });
        Self { base: ModelBase::default(), body, tentacles }
    }
}

impl Model for GhastModel {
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
        for (i, t) in self.tentacles.iter_mut().enumerate() {
            t.x_rot = 0.2 * mth::sin(p.bob * 0.3 + i as f32) + 0.4;
        }
    }
}
