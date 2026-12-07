//! `world.level.tile.DetectorRailTile`: the detector rail, a straight rail that powers while a minecart is on it
//! (WP05).

use super::rail::{rail_get_texture_data, rail_props, rail_shape_methods};
use super::{Block, BlockProps, Icon};

pub struct DetectorRailBlock {
    props: BlockProps,
}

impl DetectorRailBlock {
    pub fn new(id: i32) -> Self {
        DetectorRailBlock { props: rail_props(id).set_ticking(true) }
    }
}

impl Block for DetectorRailBlock {
    block_props!();
    rail_shape_methods!();

    fn get_texture_data(&self, _face: i32, data: i32) -> Icon {
        rail_get_texture_data(&self.props, true, data)
    }

    fn get_tick_delay(&self) -> i32 {
        20
    }

    fn is_signal_source(&self) -> bool {
        true
    }
}
