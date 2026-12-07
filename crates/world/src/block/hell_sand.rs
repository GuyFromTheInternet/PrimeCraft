//! `world.level.tile.HellSandTile`: soul sand, an eighth lower to stand in, which slows what walks in it.

use super::{Block, BlockProps};
use crate::entity::Entity;
use crate::level::Level;
use crate::level::LevelSource;
use crate::material;
use pc_core::Aabb;

pub struct HellSandBlock {
    props: BlockProps,
}

impl HellSandBlock {
    pub fn new(id: i32) -> Self {
        HellSandBlock { props: BlockProps::new(id, &material::SAND, true) }
    }
}

impl Block for HellSandBlock {
    block_props!();

    fn entity_inside(&self, _level: &mut Level, _x: i32, _y: i32, _z: i32, entity: &mut dyn Entity) {
        let b = entity.base_mut();
        b.xd *= 0.4;
        b.zd *= 0.4;
    }

    fn get_aabb(&self, _level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Option<Aabb> {
        let r = 0.125f32;
        Some(Aabb::new(x as f64, y as f64, z as f64, (x + 1) as f64, ((y + 1) as f32 - r) as f64, (z + 1) as f64))
    }
}
