//! `client.renderer.tileentity.SignRenderer`: a sign's board, on its post or against its wall, and its four lines of
//! text in black, the line being typed between `> ` and ` <`.

use super::SignView;
use super::block_entity::bind_texture;
use crate::entity::Frame;
use crate::model::ModelBuffer;
use crate::model::sign::SignModel;
use pc_world::ids::block as block_ids;

/// See the module docs.
pub struct SignRenderer {
    sign_model: SignModel,
    out: ModelBuffer,
}

impl Default for SignRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl SignRenderer {
    pub fn new() -> Self {
        Self { sign_model: SignModel::new(), out: ModelBuffer::new() }
    }

    /// `render(sign, x, y, z, a)`: the sign at block (`bx`, `by`, `bz`), drawn at (`x`, `y`, `z`) from the camera.
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        frame: &mut Frame<'_>,
        sign: &SignView<'_>,
        bx: i32,
        by: i32,
        bz: i32,
        x: f64,
        y: f64,
        z: f64,
    ) {
        let tile = frame.level.get_tile(bx, by, bz);
        let data = frame.level.get_data(bx, by, bz);
        let rs = &mut *frame.rs;
        rs.push_matrix();
        let size = 0.6666667f32;
        if tile == block_ids::SIGN {
            rs.translate(x as f32 + 0.5, y as f32 + 0.75 * size, z as f32 + 0.5);
            let rot = (data * 360) as f32 / 16.0;
            rs.rotate(-rot, 0.0, 1.0, 0.0);
            self.sign_model.cube2.visible = true;
        } else {
            let face = data;
            let mut rot = 0.0f32;
            if face == 2 {
                rot = 180.0;
            }
            if face == 4 {
                rot = 90.0;
            }
            if face == 5 {
                rot = -90.0;
            }
            rs.translate(x as f32 + 0.5, y as f32 + 0.75 * size, z as f32 + 0.5);
            rs.rotate(-rot, 0.0, 1.0, 0.0);
            rs.translate(0.0, -0.3125, -0.4375);
            self.sign_model.cube2.visible = false;
        }

        bind_texture(frame, "/item/sign.png");
        let rs = &mut *frame.rs;
        rs.push_matrix();
        rs.scale(size, -size, -size);
        self.sign_model.render(&mut self.out);
        self.out.draw(rs);
        rs.pop_matrix();
        let font = frame.font;
        let s = 0.016666668f32 * size;
        rs.translate(0.0, 0.5 * size, 0.07 * size);
        rs.scale(s, -s, s);
        rs.normal(0.0, 0.0, -s);
        rs.depth_mask(false);
        let col = 0;
        let lines = sign.messages.len() as i32;
        for (i, msg) in sign.messages.iter().enumerate() {
            let i = i as i32;
            let msg = if i == sign.selected_line { format!("> {msg} <") } else { msg.clone() };
            font.draw(frame.rs, frame.textures, frame.t, &msg, -font.width(&msg) / 2, i * 10 - lines * 5, col);
        }
        let rs = &mut *frame.rs;
        rs.depth_mask(true);
        rs.color(1.0, 1.0, 1.0, 1.0);
        rs.pop_matrix();
    }
}
