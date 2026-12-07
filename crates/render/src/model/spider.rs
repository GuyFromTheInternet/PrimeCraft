//! The spider's model: a head, two body parts and eight legs (Java: `client.model.SpiderModel`).

use super::quadruped::DEG;
use super::{Cube, Model, ModelBase, ModelBuffer, Pose};
use pc_core::mth;
use std::f64::consts::PI;

#[derive(Clone, Debug)]
pub struct SpiderModel {
    pub base: ModelBase,
    pub head: Cube,
    pub body0: Cube,
    pub body1: Cube,
    pub legs: [Cube; 8],
}

impl Default for SpiderModel {
    fn default() -> Self {
        Self::new()
    }
}

impl SpiderModel {
    pub fn new() -> Self {
        let g = 0.0;
        let yo = 15.0;
        let mut head = Cube::new(32, 4);
        head.add_box(-4.0, -4.0, -8.0, 8, 8, 8, g);
        head.set_pos(0.0, yo, -3.0);
        let mut body0 = Cube::new(0, 0);
        body0.add_box(-3.0, -3.0, -3.0, 6, 6, 6, g);
        body0.set_pos(0.0, yo, 0.0);
        let mut body1 = Cube::new(0, 12);
        body1.add_box(-5.0, -4.0, -6.0, 10, 8, 12, g);
        body1.set_pos(0.0, yo, 9.0);
        // Even legs on the left reach out to -x, odd ones on the right to +x; pairs from back (z 2) to front (z -1).
        let legs = std::array::from_fn(|i| {
            let mut leg = Cube::new(18, 0);
            let right = i % 2 == 1;
            leg.add_box(if right { -1.0 } else { -15.0 }, -1.0, -1.0, 16, 2, 2, g);
            leg.set_pos(if right { 4.0 } else { -4.0 }, yo, 2.0 - (i / 2) as f32);
            leg
        });
        Self { base: ModelBase::default(), head, body0, body1, legs }
    }
}

impl Model for SpiderModel {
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
        self.body0.render(s, out);
        self.body1.render(s, out);
        for leg in &mut self.legs {
            leg.render(s, out);
        }
    }

    fn setup_anim(&mut self, p: &Pose) {
        self.head.y_rot = p.y_rot / DEG;
        self.head.x_rot = p.x_rot / DEG;
        let l = &mut self.legs;
        let sr = (PI / 4.0) as f32;
        l[0].z_rot = -sr;
        l[1].z_rot = sr;
        l[2].z_rot = -sr * 0.74;
        l[3].z_rot = sr * 0.74;
        l[4].z_rot = -sr * 0.74;
        l[5].z_rot = sr * 0.74;
        l[6].z_rot = -sr;
        l[7].z_rot = sr;
        let ro = -0.0f32;
        let ur = (PI / 8.0) as f32;
        l[0].y_rot = ur * 2.0 + ro;
        l[1].y_rot = -ur * 2.0 - ro;
        l[2].y_rot = ur * 1.0 + ro;
        l[3].y_rot = -ur * 1.0 - ro;
        l[4].y_rot = -ur * 1.0 + ro;
        l[5].y_rot = ur * 1.0 - ro;
        l[6].y_rot = -ur * 2.0 + ro;
        l[7].y_rot = ur * 2.0 - ro;
        let t = p.time;
        let c0 = -(mth::cos(t * 0.6662 * 2.0 + 0.0) * 0.4) * p.r;
        let c1 = -(mth::cos(t * 0.6662 * 2.0 + PI as f32) * 0.4) * p.r;
        let c2 = -(mth::cos(t * 0.6662 * 2.0 + (PI / 2.0) as f32) * 0.4) * p.r;
        let c3 = -(mth::cos(t * 0.6662 * 2.0 + (PI * 3.0 / 2.0) as f32) * 0.4) * p.r;
        let s0 = (mth::sin(t * 0.6662 + 0.0) * 0.4).abs() * p.r;
        let s1 = (mth::sin(t * 0.6662 + PI as f32) * 0.4).abs() * p.r;
        let s2 = (mth::sin(t * 0.6662 + (PI / 2.0) as f32) * 0.4).abs() * p.r;
        let s3 = (mth::sin(t * 0.6662 + (PI * 3.0 / 2.0) as f32) * 0.4).abs() * p.r;
        l[0].y_rot += c0;
        l[1].y_rot += -c0;
        l[2].y_rot += c1;
        l[3].y_rot += -c1;
        l[4].y_rot += c2;
        l[5].y_rot += -c2;
        l[6].y_rot += c3;
        l[7].y_rot += -c3;
        l[0].z_rot += s0;
        l[1].z_rot += -s0;
        l[2].z_rot += s1;
        l[3].z_rot += -s1;
        l[4].z_rot += s2;
        l[5].z_rot += -s2;
        l[6].z_rot += s3;
        l[7].z_rot += -s3;
    }
}
