//! `world.level.tile.BookshelfTile`: the bookshelf, with planks on top and bottom.

use super::{Block, BlockProps, Icon, blocks};
use crate::material;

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

    fn get_texture(&self, face: i32) -> Icon {
        if face <= 1 { blocks().block(crate::ids::block::WOOD).get_texture(face) } else { self.props.icon() }
    }
}
