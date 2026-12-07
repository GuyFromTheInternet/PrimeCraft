//! `world.level.tile.HellSandTile`: soul sand, an eighth lower to stand in. Slowing entities is WP05's.

use super::{Block, BlockProps};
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

    fn get_aabb(&self, _level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Option<Aabb> {
        let r = 0.125f32;
        Some(Aabb::new(x as f64, y as f64, z as f64, (x + 1) as f64, ((y + 1) as f32 - r) as f64, (z + 1) as f64))
    }
}
