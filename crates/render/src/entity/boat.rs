//! `client.renderer.entity.BoatRenderer`: a boat, rocking when hit.

use super::EntityContext;
use crate::model::{BoatModel, Model, ModelBuffer, Pose};
use pc_core::mth;
use pc_world::entity::Entity;
use pc_world::entity::item::Boat;

pub struct BoatRenderer {
    model: BoatModel,
    out: ModelBuffer,
}

impl Default for BoatRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl BoatRenderer {
    pub fn new() -> Self {
        Self { model: BoatModel::new(), out: ModelBuffer::new() }
    }

    /// `render`.
    #[allow(clippy::too_many_arguments)]
    pub fn render(&mut self, c: &mut EntityContext<'_>, e: &dyn Entity, x: f64, y: f64, z: f64, rot: f32, a: f32) {
        let Some(boat) = e.downcast_ref::<Boat>() else { return };
        c.rs.push_matrix();
        c.rs.translate(x as f32, y as f32, z as f32);
        c.rs.rotate(180.0 - rot, 0.0, 1.0, 0.0);
        let hurt = boat.hurt_time as f32 - a;
        let mut dmg = boat.damage as f32 - a;
        if dmg < 0.0 {
            dmg = 0.0;
        }
        if hurt > 0.0 {
            c.rs.rotate(mth::sin(hurt) * hurt * dmg / 10.0 * boat.hurt_dir as f32, 1.0, 0.0, 0.0);
        }
        c.bind_block_atlas();
        let ss = 0.75f32;
        c.rs.scale(ss, ss, ss);
        c.rs.scale(1.0 / ss, 1.0 / ss, 1.0 / ss);
        c.bind_texture("/item/boat.png");
        c.rs.scale(-1.0, -1.0, 1.0);
        let pose = Pose { time: 0.0, r: 0.0, bob: -0.1, y_rot: 0.0, x_rot: 0.0, scale: 0.0625 };
        self.model.render(&mut self.out, &pose);
        self.out.draw(c.rs);
        c.rs.pop_matrix();
    }
}
