//! The skeleton's model: the zombie's, with thin arms and legs (Java: `client.model.SkeletonModel`).

use super::{Cube, HumanoidModel};

pub fn new() -> HumanoidModel {
    let mut m = super::zombie::new();
    let g = 0.0;
    m.arm0 = Cube::new(40, 16);
    m.arm0.add_box(-1.0, -2.0, -1.0, 2, 12, 2, g);
    m.arm0.set_pos(-5.0, 2.0, 0.0);
    m.arm1 = Cube::new(40, 16);
    m.arm1.mirror = true;
    m.arm1.add_box(-1.0, -2.0, -1.0, 2, 12, 2, g);
    m.arm1.set_pos(5.0, 2.0, 0.0);
    m.leg0 = Cube::new(0, 16);
    m.leg0.add_box(-1.0, 0.0, -1.0, 2, 12, 2, g);
    m.leg0.set_pos(-2.0, 12.0, 0.0);
    m.leg1 = Cube::new(0, 16);
    m.leg1.mirror = true;
    m.leg1.add_box(-1.0, 0.0, -1.0, 2, 12, 2, g);
    m.leg1.set_pos(2.0, 12.0, 0.0);
    m
}
