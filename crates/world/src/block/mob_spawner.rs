//! `world.level.tile.MobSpawnerTile`: the monster spawner cage. Spawning is WP05's.

use super::entity::{entity_tile_methods, entity_tile_props};
use super::{Block, BlockProps};
use crate::material;

pub struct MobSpawnerBlock {
    props: BlockProps,
}

impl MobSpawnerBlock {
    pub fn new(id: i32) -> Self {
        MobSpawnerBlock { props: entity_tile_props(id, &material::STONE, false) }
    }
}

impl Block for MobSpawnerBlock {
    block_props!();
    entity_tile_methods!("MobSpawner");

    fn is_solid_render(&self) -> bool {
        false
    }
}
