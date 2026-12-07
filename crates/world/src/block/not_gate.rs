//! `world.level.tile.NotGateTile`: the redstone torch, off and on, a torch with a dust-red top. Its switching (and
//! `recentToggles`, kept by the level) is WP05's.

use super::torch::{torch_props, torch_shape_methods};
use super::{Block, BlockProps, Icon, blocks};

pub struct NotGateBlock {
    props: BlockProps,
    on: bool,
}

impl NotGateBlock {
    pub fn new(id: i32, on: bool) -> Self {
        NotGateBlock { props: torch_props(id).set_ticking(true), on }
    }

    pub fn is_on(&self) -> bool {
        self.on
    }
}

impl Block for NotGateBlock {
    block_props!();
    torch_shape_methods!();

    fn get_texture_data(&self, face: i32, data: i32) -> Icon {
        if face == 1 {
            blocks().block(crate::ids::block::RED_STONE_DUST).get_texture_data(face, data)
        } else {
            self.get_texture(face)
        }
    }

    fn get_tick_delay(&self) -> i32 {
        2
    }

    fn is_signal_source(&self) -> bool {
        true
    }
}
