//! `world.level.tile.BookshelfTile`: the bookshelf, with planks on top and bottom.

use super::{Block, BlockProps, Icon, blocks};
use crate::material;
use pc_core::JavaRandom;

pub struct BookshelfBlock {
    props: BlockProps,
}

impl BookshelfBlock {
    pub fn new(id: i32) -> Self {
        BookshelfBlock { props: BlockProps::new(id, &material::WOOD, true) }
    }
}

impl Block for BookshelfBlock {
    block_props!();

    fn get_resource_count(&self, _random: &mut JavaRandom) -> i32 {
        0
    }

    fn get_texture(&self, face: i32) -> Icon {
        if face <= 1 { blocks().block(crate::ids::block::WOOD).get_texture(face) } else { self.props.icon() }
    }
}
