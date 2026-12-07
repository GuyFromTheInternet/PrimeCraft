//! `world.level.tile.CropTile`: wheat, in eight stages. Growth and drops are WP05's.

use super::bush::{bush_props, bush_shape_methods};
use super::{Block, BlockProps, Icon};

/// `CropTile.STAGES`.
pub const STAGES: i32 = 8;

const ICONS: [&str; 8] = [
    "wheat_stage_0",
    "wheat_stage_1",
    "wheat_stage_2",
    "wheat_stage_3",
    "wheat_stage_4",
    "wheat_stage_5",
    "wheat_stage_6",
    "wheat_stage_7",
];

pub struct CropBlock {
    props: BlockProps,
}

impl CropBlock {
    pub fn new(id: i32) -> Self {
        let ss = 0.5f32;
        CropBlock {
            props: bush_props(id).set_ticking(true).set_shape(0.5 - ss, 0.0, 0.5 - ss, 0.5 + ss, 0.25, 0.5 + ss),
        }
    }
}

impl Block for CropBlock {
    block_props!();
    bush_shape_methods!();

    fn get_render_shape(&self) -> i32 {
        6
    }

    fn get_texture(&self, _face: i32) -> Icon {
        Icon::new(ICONS[0])
    }

    fn get_texture_data(&self, _face: i32, data: i32) -> Icon {
        let data = if !(0..STAGES).contains(&data) { STAGES - 1 } else { data };
        Icon::new(ICONS[data as usize])
    }
}
