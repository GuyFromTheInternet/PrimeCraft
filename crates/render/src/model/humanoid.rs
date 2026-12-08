//! The humanoid model of players, zombies, skeletons and armour (Java: `client.model.HumanoidModel`, with
//! `ZombieModel`'s arms, which zombies and skeletons pose with).

use super::quadruped::DEG;
use super::{Cube, Model, ModelBase, ModelBuffer, Pose};
use pc_core::mth;
use std::f64::consts::PI;

/// How the arms are posed: as a player's, or held out in front as a zombie's and a skeleton's.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Arms {
    Humanoid,
    Zombie,
}

#[derive(Clone, Debug)]
pub struct HumanoidModel {
    pub base: ModelBase,
    pub head: Cube,
    pub hair: Cube,
    pub body: Cube,
    pub arm0: Cube,
    pub arm1: Cube,
    pub leg0: Cube,
    pub leg1: Cube,
    pub ear: Cube,
    pub cloak: Cube,
    pub holding_left_hand: bool,
    pub holding_right_hand: bool,
    pub sneaking: bool,
    pub arms: Arms,
}

impl Default for HumanoidModel {
    fn default() -> Self {
        Self::new(0.0, 0.0)
    }
}

impl HumanoidModel {
    /// Boxes grown by `g` (armour is a humanoid grown by 0.5 or 1), all moved down by `y_offset`.
    pub fn new(g: f32, y_offset: f32) -> Self {
        let mut cloak = Cube::new(0, 0);
        cloak.add_box(-5.0, 0.0, -1.0, 10, 16, 1, g);
        let mut ear = Cube::new(24, 0);
        ear.add_box(-3.0, -6.0, -1.0, 6, 6, 1, g);
        let mut head = Cube::new(0, 0);
        head.add_box(-4.0, -8.0, -4.0, 8, 8, 8, g);
        head.set_pos(0.0, 0.0 + y_offset, 0.0);
        let mut hair = Cube::new(32, 0);
        hair.add_box(-4.0, -8.0, -4.0, 8, 8, 8, g + 0.5);
        hair.set_pos(0.0, 0.0 + y_offset, 0.0);
        let mut body = Cube::new(16, 16);
        body.add_box(-4.0, 0.0, -2.0, 8, 12, 4, g);
        body.set_pos(0.0, 0.0 + y_offset, 0.0);
        let mut arm0 = Cube::new(40, 16);
        arm0.add_box(-3.0, -2.0, -2.0, 4, 12, 4, g);
        arm0.set_pos(-5.0, 2.0 + y_offset, 0.0);
        let mut arm1 = Cube::new(40, 16);
        arm1.mirror = true;
        arm1.add_box(-1.0, -2.0, -2.0, 4, 12, 4, g);
        arm1.set_pos(5.0, 2.0 + y_offset, 0.0);
        let mut leg0 = Cube::new(0, 16);
        leg0.add_box(-2.0, 0.0, -2.0, 4, 12, 4, g);
        leg0.set_pos(-2.0, 12.0 + y_offset, 0.0);
        let mut leg1 = Cube::new(0, 16);
        leg1.mirror = true;
        leg1.add_box(-2.0, 0.0, -2.0, 4, 12, 4, g);
        leg1.set_pos(2.0, 12.0 + y_offset, 0.0);
        Self {
            base: ModelBase::default(),
            head,
            hair,
            body,
            arm0,
            arm1,
            leg0,
            leg1,
            ear,
            cloak,
            holding_left_hand: false,
            holding_right_hand: false,
            sneaking: false,
            arms: Arms::Humanoid,
        }
    }

    /// The seven parts, posed as they are.
    pub fn render_parts(&mut self, out: &mut ModelBuffer, scale: f32) {
        self.head.render(scale, out);
        self.body.render(scale, out);
        self.arm0.render(scale, out);
        self.arm1.render(scale, out);
        self.leg0.render(scale, out);
        self.leg1.render(scale, out);
        self.hair.render(scale, out);
    }

    fn humanoid_anim(&mut self, p: &Pose) {
        let (time, r, bob) = (p.time, p.r, p.bob);
        let pi = std::f32::consts::PI;
        self.head.y_rot = p.y_rot / DEG;
        self.head.x_rot = p.x_rot / DEG;
        self.hair.y_rot = self.head.y_rot;
        self.hair.x_rot = self.head.x_rot;
        self.arm0.x_rot = mth::cos(time * 0.6662 + pi) * 2.0 * r * 0.5;
        self.arm1.x_rot = mth::cos(time * 0.6662) * 2.0 * r * 0.5;
        self.arm0.z_rot = 0.0;
        self.arm1.z_rot = 0.0;
        self.leg0.x_rot = mth::cos(time * 0.6662) * 1.4 * r;
        self.leg1.x_rot = mth::cos(time * 0.6662 + pi) * 1.4 * r;
        self.leg0.y_rot = 0.0;
        self.leg1.y_rot = 0.0;
        if self.base.riding {
            self.arm0.x_rot += (-PI / 5.0) as f32;
            self.arm1.x_rot += (-PI / 5.0) as f32;
            self.leg0.x_rot = (-PI * 2.0 / 5.0) as f32;
            self.leg1.x_rot = (-PI * 2.0 / 5.0) as f32;
            self.leg0.y_rot = (PI / 10.0) as f32;
            self.leg1.y_rot = (-PI / 10.0) as f32;
        }
        if self.holding_left_hand {
            self.arm1.x_rot = self.arm1.x_rot * 0.5 - (PI / 10.0) as f32;
        }
        if self.holding_right_hand {
            self.arm0.x_rot = self.arm0.x_rot * 0.5 - (PI / 10.0) as f32;
        }
        self.arm0.y_rot = 0.0;
        self.arm1.y_rot = 0.0;
        let attack_time = self.base.attack_time;
        if attack_time > -9990.0 {
            let mut swing = attack_time;
            self.body.y_rot = mth::sin(mth::sqrt(swing) * pi * 2.0) * 0.2;
            self.arm0.z = mth::sin(self.body.y_rot) * 5.0;
            self.arm0.x = -mth::cos(self.body.y_rot) * 5.0;
            self.arm1.z = -mth::sin(self.body.y_rot) * 5.0;
            self.arm1.x = mth::cos(self.body.y_rot) * 5.0;
            self.arm0.y_rot += self.body.y_rot;
            self.arm1.y_rot += self.body.y_rot;
            self.arm1.x_rot += self.body.y_rot;
            swing = 1.0 - attack_time;
            swing *= swing;
            swing *= swing;
            swing = 1.0 - swing;
            let aa = mth::sin(swing * pi);
            let bb = mth::sin(attack_time * pi) * -(self.head.x_rot - 0.7) * 0.75;
            self.arm0.x_rot = (self.arm0.x_rot as f64 - (aa as f64 * 1.2 + bb as f64)) as f32;
            self.arm0.y_rot += self.body.y_rot * 2.0;
            self.arm0.z_rot = mth::sin(attack_time * pi) * -0.4;
        }
        if self.sneaking {
            self.body.x_rot = 0.5;
            self.leg0.x_rot -= 0.0;
            self.leg1.x_rot -= 0.0;
            self.arm0.x_rot += 0.4;
            self.arm1.x_rot += 0.4;
            self.leg0.z = 4.0;
            self.leg1.z = 4.0;
            self.leg0.y = 9.0;
            self.leg1.y = 9.0;
            self.head.y = 1.0;
        } else {
            self.body.x_rot = 0.0;
            self.leg0.z = 0.0;
            self.leg1.z = 0.0;
            self.leg0.y = 12.0;
            self.leg1.y = 12.0;
            self.head.y = 0.0;
        }
        self.arm0.z_rot += mth::cos(bob * 0.09) * 0.05 + 0.05;
        self.arm1.z_rot -= mth::cos(bob * 0.09) * 0.05 + 0.05;
        self.arm0.x_rot += mth::sin(bob * 0.067) * 0.05;
        self.arm1.x_rot -= mth::sin(bob * 0.067) * 0.05;
    }

    /// Deadmau5's ears, turned with the head.
    pub fn render_ears(&mut self, scale: f32, out: &mut ModelBuffer) {
        self.ear.y_rot = self.head.y_rot;
        self.ear.x_rot = self.head.x_rot;
        self.ear.x = 0.0;
        self.ear.y = 0.0;
        self.ear.render(scale, out);
    }

    pub fn render_cloak(&mut self, scale: f32, out: &mut ModelBuffer) {
        self.cloak.render(scale, out);
    }
}

impl Model for HumanoidModel {
    fn base(&self) -> &ModelBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut ModelBase {
        &mut self.base
    }

    fn render(&mut self, out: &mut ModelBuffer, pose: &Pose) {
        self.setup_anim(pose);
        self.render_parts(out, pose.scale);
    }

    fn setup_anim(&mut self, pose: &Pose) {
        self.humanoid_anim(pose);
        if self.arms == Arms::Zombie {
            super::zombie::setup_anim(self, pose);
        }
    }

    fn as_humanoid_mut(&mut self) -> Option<&mut HumanoidModel> {
        Some(self)
    }
}
