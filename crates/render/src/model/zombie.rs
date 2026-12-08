//! The zombie's model: a humanoid holding its arms out in front (Java: `client.model.ZombieModel`).

use super::HumanoidModel;
use super::Pose;
use super::humanoid::Arms;
use pc_core::mth;
use std::f64::consts::PI;

pub fn new() -> HumanoidModel {
    HumanoidModel { arms: Arms::Zombie, ..HumanoidModel::new(0.0, 0.0) }
}

/// The arms held out, swinging down to strike, after the humanoid's pose.
pub(crate) fn setup_anim(m: &mut HumanoidModel, p: &Pose) {
    let pi = std::f32::consts::PI;
    let attack_time = m.base.attack_time;
    let attack2 = mth::sin(attack_time * pi);
    let attack = mth::sin((1.0 - (1.0 - attack_time) * (1.0 - attack_time)) * pi);
    m.arm0.z_rot = 0.0;
    m.arm1.z_rot = 0.0;
    m.arm0.y_rot = -(0.1 - attack2 * 0.6);
    m.arm1.y_rot = 0.1 - attack2 * 0.6;
    m.arm0.x_rot = (-PI / 2.0) as f32;
    m.arm1.x_rot = (-PI / 2.0) as f32;
    m.arm0.x_rot -= attack2 * 1.2 - attack * 0.4;
    m.arm1.x_rot -= attack2 * 1.2 - attack * 0.4;
    m.arm0.z_rot += mth::cos(p.bob * 0.09) * 0.05 + 0.05;
    m.arm1.z_rot -= mth::cos(p.bob * 0.09) * 0.05 + 0.05;
    m.arm0.x_rot += mth::sin(p.bob * 0.067) * 0.05;
    m.arm1.x_rot -= mth::sin(p.bob * 0.067) * 0.05;
}
