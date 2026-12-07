//! `world.level.tile.TreeTile`: logs of oak, spruce and birch.

use super::{Block, BlockProps, Icon};
use crate::material;

/// `TreeTile.TYPE_NAMES`.
pub const TYPE_NAMES: [&str; 3] = ["oak", "spruce", "birch"];

const SIDES: [&str; 3] = ["log_oak", "log_spruce", "log_birch"];
const TOPS: [&str; 3] = ["log_oak_top", "log_spruce_top", "log_birch_top"];

pub struct TreeBlock {
    props: BlockProps,
}

impl TreeBlock {
    pub fn new(id: i32) -> Self {
        TreeBlock { props: BlockProps::new(id, &material::WOOD, true) }
    }
}

impl Block for TreeBlock {
    block_props!();

    /// `this.icon` is the oak side.
    fn get_texture(&self, _face: i32) -> Icon {
        Icon::new(SIDES[0])
    }

    fn get_texture_data(&self, face: i32, data: i32) -> Icon {
        let type_ = if data >= 0 && (data as usize) < TYPE_NAMES.len() { data as usize } else { 0 };
        if face != 0 && face != 1 { Icon::new(SIDES[type_]) } else { Icon::new(TOPS[type_]) }
    }
}
