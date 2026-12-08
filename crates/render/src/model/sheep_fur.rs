//! The sheep's wool, drawn over the shorn sheep in the wool's colour (Java: `client.model.SheepFurModel`).

use super::{Cube, QuadrupedModel};

pub fn new() -> QuadrupedModel {
    let mut m = QuadrupedModel::new(12, 0.0);
    m.head = Cube::new(0, 0);
    m.head.add_box(-3.0, -4.0, -4.0, 6, 6, 6, 0.6);
    m.head.set_pos(0.0, 6.0, -8.0);
    m.body = Cube::new(28, 8);
    m.body.add_box(-4.0, -10.0, -7.0, 8, 16, 6, 1.75);
    m.body.set_pos(0.0, 5.0, 2.0);
    let g = 0.5;
    let leg = |x: f32, z: f32| {
        let mut leg = Cube::new(0, 16);
        leg.add_box(-2.0, 0.0, -2.0, 4, 6, 4, g);
        leg.set_pos(x, 12.0, z);
        leg
    };
    m.leg0 = leg(-3.0, 7.0);
    m.leg1 = leg(3.0, 7.0);
    m.leg2 = leg(-3.0, -5.0);
    m.leg3 = leg(3.0, -5.0);
    m
}
