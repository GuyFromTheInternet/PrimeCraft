//! The cow's model: a quadruped with horns and an udder (Java: `client.model.CowModel`).

use super::{Cube, Model, ModelBase, ModelBuffer, Pose, QuadrupedModel};

#[derive(Clone, Debug)]
pub struct CowModel {
    pub quadruped: QuadrupedModel,
    pub udder: Cube,
    pub horn1: Cube,
    pub horn2: Cube,
}

impl Default for CowModel {
    fn default() -> Self {
        Self::new()
    }
}

impl CowModel {
    pub fn new() -> Self {
        let mut q = QuadrupedModel::new(12, 0.0);
        q.head = Cube::new(0, 0);
        q.head.add_box(-4.0, -4.0, -6.0, 8, 8, 6, 0.0);
        q.head.set_pos(0.0, 4.0, -8.0);
        let mut horn1 = Cube::new(22, 0);
        horn1.add_box(-4.0, -5.0, -4.0, 1, 3, 1, 0.0);
        horn1.set_pos(0.0, 3.0, -7.0);
        let mut horn2 = Cube::new(22, 0);
        horn2.add_box(3.0, -5.0, -4.0, 1, 3, 1, 0.0);
        horn2.set_pos(0.0, 3.0, -7.0);
        let mut udder = Cube::new(52, 0);
        udder.add_box(-2.0, -3.0, 0.0, 4, 6, 2, 0.0);
        udder.set_pos(0.0, 14.0, 6.0);
        udder.x_rot = std::f32::consts::FRAC_PI_2;
        q.body = Cube::new(18, 4);
        q.body.add_box(-6.0, -10.0, -7.0, 12, 18, 10, 0.0);
        q.body.set_pos(0.0, 5.0, 2.0);
        q.leg0.x -= 1.0;
        q.leg1.x += 1.0;
        q.leg0.z += 0.0;
        q.leg1.z += 0.0;
        q.leg2.x -= 1.0;
        q.leg3.x += 1.0;
        q.leg2.z -= 1.0;
        q.leg3.z -= 1.0;
        Self { quadruped: q, udder, horn1, horn2 }
    }
}

impl Model for CowModel {
    fn base(&self) -> &ModelBase {
        &self.quadruped.base
    }

    fn base_mut(&mut self) -> &mut ModelBase {
        &mut self.quadruped.base
    }

    fn render(&mut self, out: &mut ModelBuffer, pose: &Pose) {
        self.setup_anim(pose);
        self.quadruped.render_parts(out, pose.scale);
        self.horn1.render(pose.scale, out);
        self.horn2.render(pose.scale, out);
        self.udder.render(pose.scale, out);
    }

    fn setup_anim(&mut self, pose: &Pose) {
        self.quadruped.pose(pose);
        let head = &self.quadruped.head;
        self.horn1.y_rot = head.y_rot;
        self.horn1.x_rot = head.x_rot;
        self.horn2.y_rot = head.y_rot;
        self.horn2.x_rot = head.x_rot;
    }
}
