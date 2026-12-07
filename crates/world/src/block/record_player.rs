//! `world.level.tile.RecordPlayerTile`: the jukebox. Playing records is WP05's.

use super::entity::{entity_tile_methods, entity_tile_props};
use super::{Block, BlockProps, Icon};
use crate::material;

pub struct RecordPlayerBlock {
    props: BlockProps,
}

impl RecordPlayerBlock {
    pub fn new(id: i32) -> Self {
        RecordPlayerBlock { props: entity_tile_props(id, &material::WOOD, true) }
    }
}

impl Block for RecordPlayerBlock {
    block_props!();
    entity_tile_methods!("RecordPlayer");

    fn get_texture(&self, face: i32) -> Icon {
        if face == 1 { Icon::new("jukebox_top") } else { Icon::new("jukebox_side") }
    }
}
