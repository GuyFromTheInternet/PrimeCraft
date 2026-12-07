//! `world.level.tile.LightGemTile`: glowstone. Its drop is WP05's.

use super::{Block, BlockProps};
use crate::material::Material;

pub struct LightGemBlock {
    props: BlockProps,
}

impl LightGemBlock {
    pub fn new(id: i32, material: &'static Material) -> Self {
        LightGemBlock { props: BlockProps::new(id, material, true) }
    }
}

impl Block for LightGemBlock {
    block_props!();
}
