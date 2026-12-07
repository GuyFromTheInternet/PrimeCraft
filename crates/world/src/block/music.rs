//! `world.level.tile.MusicTile`: the note block. Playing notes is WP05's.

use super::entity::{entity_tile_methods, entity_tile_props};
use super::{Block, BlockProps};
use crate::material;

pub struct MusicBlock {
    props: BlockProps,
}

impl MusicBlock {
    pub fn new(id: i32) -> Self {
        MusicBlock { props: entity_tile_props(id, &material::WOOD, true) }
    }
}

impl Block for MusicBlock {
    block_props!();
    entity_tile_methods!("Music");
}
