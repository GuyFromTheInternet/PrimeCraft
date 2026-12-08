//! `world.level.tile.ClothTile`: wool in sixteen colours, chosen by data.

use super::{Block, BlockProps, Icon};
use crate::material;

/// `ClothTile.COLOR_NAMES`, by data value.
pub const COLOR_NAMES: [&str; 16] = [
    "white",
    "orange",
    "magenta",
    "light_blue",
    "yellow",
    "lime",
    "pink",
    "gray",
    "silver",
    "cyan",
    "purple",
    "blue",
    "brown",
    "green",
    "red",
    "black",
];

const ICONS: [&str; 16] = [
    "wool_colored_white",
    "wool_colored_orange",
    "wool_colored_magenta",
    "wool_colored_light_blue",
    "wool_colored_yellow",
    "wool_colored_lime",
    "wool_colored_pink",
    "wool_colored_gray",
    "wool_colored_silver",
    "wool_colored_cyan",
    "wool_colored_purple",
    "wool_colored_blue",
    "wool_colored_brown",
    "wool_colored_green",
    "wool_colored_red",
    "wool_colored_black",
];

pub struct ClothBlock {
    props: BlockProps,
}

impl ClothBlock {
    /// `new ClothTile()`: always id 35.
    pub fn new() -> Self {
        ClothBlock { props: BlockProps::new(crate::ids::block::CLOTH, &material::CLOTH, true) }
    }

    /// `ClothTile.getTileDataForItemAuxValue`: the dye's aux value counts the other way.
    pub fn get_tile_data_for_item_aux_value(aux: i32) -> i32 {
        !aux & 15
    }

    /// `ClothTile.getItemAuxValueForTileData`.
    pub fn get_item_aux_value_for_tile_data(data: i32) -> i32 {
        !data & 15
    }
}

impl Block for ClothBlock {
    block_props!();

    /// The wool's colour: its data.
    fn get_spawn_resources_aux_value(&self, data: i32) -> i32 {
        data
    }

    fn get_texture(&self, _face: i32) -> Icon {
        Icon::new(ICONS[0])
    }

    fn get_texture_data(&self, _face: i32, data: i32) -> Icon {
        Icon::new(ICONS[(data & 15) as usize])
    }
}
