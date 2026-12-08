//! The sign's board and post (Java: `client.model.SignModel`). Not a mob's model: it has no pose.

use super::{Cube, ModelBuffer};

#[derive(Clone, Debug)]
pub struct SignModel {
    pub cube: Cube,
    pub cube2: Cube,
}

impl Default for SignModel {
    fn default() -> Self {
        Self::new()
    }
}

impl SignModel {
    pub fn new() -> Self {
        let mut cube = Cube::new(0, 0);
        cube.add_box(-12.0, -14.0, -1.0, 24, 12, 2, 0.0);
        let mut cube2 = Cube::new(0, 14);
        cube2.add_box(-1.0, -2.0, -1.0, 2, 14, 2, 0.0);
        Self { cube, cube2 }
    }

    /// The board and the post (the sign's renderer hides the post on a wall sign).
    pub fn render(&mut self, out: &mut ModelBuffer) {
        self.cube.render(0.0625, out);
        self.cube2.render(0.0625, out);
    }
}
