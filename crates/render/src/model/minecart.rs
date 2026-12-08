//! The minecart's model: a floor, four sides and the inside floor, which rises and falls with `bob` (Java:
//! `client.model.MinecartModel`).

use super::{Cube, Model, ModelBase, ModelBuffer, Pose};
use std::f64::consts::PI;

#[derive(Clone, Debug)]
pub struct MinecartModel {
    pub base: ModelBase,
    /// The Java's array had room for a seventh part that was never made or drawn.
    pub cubes: [Cube; 6],
}

impl Default for MinecartModel {
    fn default() -> Self {
        Self::new()
    }
}

impl MinecartModel {
    pub fn new() -> Self {
        let mut cubes =
            [Cube::new(0, 10), Cube::new(0, 0), Cube::new(0, 0), Cube::new(0, 0), Cube::new(0, 0), Cube::new(44, 10)];
        let (w, d, h, y_off) = (20, 8, 16, 4);
        cubes[0].add_box((-w / 2) as f32, (-h / 2) as f32, -1.0, w, h, 2, 0.0);
        cubes[0].set_pos(0.0, y_off as f32, 0.0);
        cubes[5].add_box((-w / 2 + 1) as f32, (-h / 2 + 1) as f32, -1.0, w - 2, h - 2, 1, 0.0);
        cubes[5].set_pos(0.0, y_off as f32, 0.0);
        for c in &mut cubes[1..5] {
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
        cubes[5].x_rot = (-PI / 2.0) as f32;
        Self { base: ModelBase::default(), cubes }
    }
}

impl Model for MinecartModel {
    fn base(&self) -> &ModelBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut ModelBase {
        &mut self.base
    }

    fn render(&mut self, out: &mut ModelBuffer, pose: &Pose) {
        self.cubes[5].y = 4.0 - pose.bob;
        for c in &mut self.cubes {
            c.render(pose.scale, out);
        }
    }
}
