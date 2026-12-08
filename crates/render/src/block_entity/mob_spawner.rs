//! `client.renderer.tileentity.MobSpawnerRenderer`: the mob a spawner makes, small and turning inside its cage.
//!
//! One mob is kept for each kind shown, and drawn by the entity renderers at every spawner of that kind. Java made it
//! with no level; here it is made with the level of the first spawner that shows it, which only seeds what its
//! constructor draws at random.

use super::MobSpawnerView;
use crate::entity::{EntityRenderDispatcher, Frame};
use pc_world::entity::Entity;
use pc_world::entity::entity_io;
use std::collections::HashMap;

/// See the module docs.
#[derive(Default)]
pub struct MobSpawnerRenderer {
    /// `models`: the mob kept for each id, none for an id that makes no entity.
    models: HashMap<String, Option<Box<dyn Entity>>>,
}

impl MobSpawnerRenderer {
    pub fn new() -> Self {
        Self::default()
    }

    /// `render(spawner, x, y, z, a)`.
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        frame: &mut Frame<'_>,
        entities: &mut EntityRenderDispatcher,
        spawner: &MobSpawnerView<'_>,
        x: f64,
        y: f64,
        z: f64,
        a: f32,
    ) {
        frame.rs.push_matrix();
        frame.rs.translate(x as f32 + 0.5, y as f32, z as f32 + 0.5);
        let level = frame.level;
        let e = self
            .models
            .entry(spawner.entity_id.to_owned())
            .or_insert_with(|| entity_io::new_entity(spawner.entity_id, level));
        if let Some(e) = e {
            let s = 0.4375f32;
            let rs = &mut *frame.rs;
            rs.translate(0.0, 0.4, 0.0);
            rs.rotate((spawner.o_spin + (spawner.spin - spawner.o_spin) * a as f64) as f32 * 10.0, 0.0, 1.0, 0.0);
            rs.rotate(-30.0, 1.0, 0.0, 0.0);
            rs.translate(0.0, -0.4, 0.0);
            rs.scale(s, s, s);
            e.base_mut().move_to(x, y, z, 0.0, 0.0);
            entities.render_at(frame, e.as_ref(), 0.0, 0.0, 0.0, 0.0, a);
        }
        frame.rs.pop_matrix();
    }
}
