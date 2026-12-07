//! `world.level.tile.TreeTile`: logs of oak, spruce and birch. A log that goes marks the leaves around it for a
//! decay check.

use super::{Block, BlockProps, Icon};
use crate::ids::block as tile;
use crate::level::Level;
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

    /// Marks the unmarked leaves within 4 blocks for a check.
    fn on_remove(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        let r = 4;
        let r2 = r + 1;
        if level.has_chunks_at(x - r2, y - r2, z - r2, x + r2, y + r2, z + r2) {
            for xo in -r..=r {
                for yo in -r..=r {
                    for zo in -r..=r {
                        let t = level.get_tile(x + xo, y + yo, z + zo);
                        if t == tile::LEAVES {
                            let current_data = level.get_data(x + xo, y + yo, z + zo);
                            if (current_data & 8) == 0 {
                                level.set_data_no_update(x + xo, y + yo, z + zo, current_data | 8);
                            }
                        }
                    }
                }
            }
        }
    }

    /// The log's type: its data.
    fn get_spawn_resources_aux_value(&self, data: i32) -> i32 {
        data
    }

    /// `this.icon` is the oak side.
    fn get_texture(&self, _face: i32) -> Icon {
        Icon::new(SIDES[0])
    }

    fn get_texture_data(&self, face: i32, data: i32) -> Icon {
        let type_ = if data >= 0 && (data as usize) < TYPE_NAMES.len() { data as usize } else { 0 };
        if face != 0 && face != 1 { Icon::new(SIDES[type_]) } else { Icon::new(TOPS[type_]) }
    }
}
