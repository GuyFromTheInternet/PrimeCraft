//! `world.level.tile.Sapling`: saplings of oak, spruce and birch. Growing into trees is WP05's (with WP09's
//! features).

use super::bush::{BUSH_RENDER_SHAPE, bush_props, bush_shape_methods};
use super::{Block, BlockProps, Icon};

/// `Sapling.TYPE_NAMES`.
pub const TYPE_NAMES: [&str; 3] = ["oak", "spruce", "birch"];

const ICONS: [&str; 3] = ["sapling_oak", "sapling_spruce", "sapling_birch"];

pub struct SaplingBlock {
    props: BlockProps,
}

impl SaplingBlock {
    pub fn new(id: i32) -> Self {
        let ss = 0.4f32;
        SaplingBlock { props: bush_props(id).set_shape(0.5 - ss, 0.0, 0.5 - ss, 0.5 + ss, ss * 2.0, 0.5 + ss) }
    }
}

impl Block for SaplingBlock {
    block_props!();
    bush_shape_methods!();

    fn get_render_shape(&self) -> i32 {
        BUSH_RENDER_SHAPE
    }

    fn get_texture(&self, _face: i32) -> Icon {
        Icon::new(ICONS[0])
    }

    /// `data & 3`; type 3 has no texture of its own and shows `this.icon`, the oak.
    fn get_texture_data(&self, _face: i32, data: i32) -> Icon {
        let data = (data & 3) as usize;
        if data < ICONS.len() { Icon::new(ICONS[data]) } else { Icon::new(ICONS[0]) }
    }
}
