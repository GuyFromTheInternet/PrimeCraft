//! The boat's model: a floor and four sides (Java: `client.model.BoatModel`).

use super::{Cube, Model, ModelBase, ModelBuffer, Pose};
use std::f64::consts::PI;

#[derive(Clone, Debug)]
pub struct BoatModel {
    pub base: ModelBase,
    pub cubes: [Cube; 5],
}

impl Default for BoatModel {
    fn default() -> Self {
        Self::new()
    }
}

impl BoatModel {
    pub fn new() -> Self {
        let mut cubes = [Cube::new(0, 8), Cube::new(0, 0), Cube::new(0, 0), Cube::new(0, 0), Cube::new(0, 0)];
        let (w, d, h, y_off) = (24, 6, 20, 4);
        cubes[0].add_box((-w / 2) as f32, (-h / 2 + 2) as f32, -3.0, w, h - 4, 4, 0.0);
        cubes[0].set_pos(0.0, y_off as f32, 0.0);
        for c in &mut cubes[1..] {
            c.add_box((-w / 2 + 2) as f32, (-d - 1) as f32, -1.0, w - 4, d, 2, 0.0);
        }
        cubes[1].set_pos((-w / 2 + 1) as f32, y_off as f32, 0.0);
        cubes[2].set_pos((w / 2 - 1) as f32, y_off as f32, 0.0);
        cubes[3].set_pos(0.0, y_off as f32, (-h / 2 + 1) as f32);
        cubes[4].set_pos(0.0, y_off as f32, (h / 2 - 1) as f32);
        cubes[0].x_rot = (PI / 2.0) as f32;
        cubes[1].y_rot = (PI * 3.0 / 2.0) as f32;
        cubes[2].y_rot = (PI / 2.0) as f32;
        cubes[3].y_rot = PI as f32;
        Self { base: ModelBase::default(), cubes }
    }
}

impl Model for BoatModel {
    fn base(&self) -> &ModelBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut ModelBase {
        &mut self.base
    }

    fn render(&mut self, out: &mut ModelBuffer, pose: &Pose) {
        for c in &mut self.cubes {
            c.render(pose.scale, out);
        }
    }
}
