//! The shorn sheep's model (Java: `client.model.SheepModel`).

use super::{Cube, QuadrupedModel};

pub fn new() -> QuadrupedModel {
    let mut m = QuadrupedModel::new(12, 0.0);
    m.head = Cube::new(0, 0);
    m.head.add_box(-3.0, -4.0, -6.0, 6, 6, 8, 0.0);
    m.head.set_pos(0.0, 6.0, -8.0);
    m.body = Cube::new(28, 8);
    m.body.add_box(-4.0, -10.0, -7.0, 8, 16, 6, 0.0);
    m.body.set_pos(0.0, 5.0, 2.0);
    m
}
