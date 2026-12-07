//! The slime's model (Java: `client.model.SlimeModel`). Made with `v_offs` 16 it is the inner cube with eyes and a
//! mouth; with 0, the translucent outer cube.

use super::{Cube, Model, ModelBase, ModelBuffer, Pose};

#[derive(Clone, Debug)]
pub struct SlimeModel {
    pub base: ModelBase,
    pub cube: Cube,
    pub eye0: Option<Cube>,
    pub eye1: Option<Cube>,
    pub mouth: Option<Cube>,
}

impl SlimeModel {
    pub fn new(v_offs: i32) -> Self {
        let mut cube = Cube::new(0, v_offs);
        cube.add_box(-4.0, 16.0, -4.0, 8, 8, 8, 0.0);
        let (mut eye0, mut eye1, mut mouth) = (None, None, None);
        if v_offs > 0 {
            cube = Cube::new(0, v_offs);
            cube.add_box(-3.0, 17.0, -3.0, 6, 6, 6, 0.0);
            let mut e0 = Cube::new(32, 0);
            e0.add_box(-3.25, 18.0, -3.5, 2, 2, 2, 0.0);
            let mut e1 = Cube::new(32, 4);
            e1.add_box(1.25, 18.0, -3.5, 2, 2, 2, 0.0);
            let mut m = Cube::new(32, 8);
            m.add_box(0.0, 21.0, -3.5, 1, 1, 1, 0.0);
            (eye0, eye1, mouth) = (Some(e0), Some(e1), Some(m));
        }
        Self { base: ModelBase::default(), cube, eye0, eye1, mouth }
    }
}

impl Model for SlimeModel {
    fn base(&self) -> &ModelBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut ModelBase {
        &mut self.base
    }

    fn render(&mut self, out: &mut ModelBuffer, pose: &Pose) {
        self.setup_anim(pose);
        self.cube.render(pose.scale, out);
        if let (Some(e0), Some(e1), Some(m)) = (&mut self.eye0, &mut self.eye1, &mut self.mouth) {
            e0.render(pose.scale, out);
            e1.render(pose.scale, out);
            m.render(pose.scale, out);
        }
    }
}
