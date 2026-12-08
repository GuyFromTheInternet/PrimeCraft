//! `world.level.tile.MobSpawnerTile`: the monster spawner cage. It drops nothing; the spawning is its block entity's
//! ([`crate::block_entity::MobSpawnerBlockEntity`]).

use super::entity::{entity_tile_methods, entity_tile_props};
use super::{Block, BlockProps};
use crate::material;
use pc_core::JavaRandom;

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

    fn get_resource(&self, _data: i32, _random: &mut JavaRandom) -> i32 {
        0
    }

    fn get_resource_count(&self, _random: &mut JavaRandom) -> i32 {
        0
    }
}
