//! `world.level.tile.Sponge`: the sponge. b1.7.3's looked for water around it when placed and did nothing with it;
//! when it goes it updates the neighbours of every block within 2.

use super::{Block, BlockProps};
use crate::material;
use crate::level::Level;

pub struct SpongeBlock {
    props: BlockProps,
}

impl SpongeBlock {
    pub fn new(id: i32) -> Self {
        SpongeBlock { props: BlockProps::new(id, &material::SPONGE, true) }
    }
}

impl Block for SpongeBlock {
    block_props!();

    fn on_remove(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        let r = 2;
        for xx in x - r..=x + r {
            for yy in y - r..=y + r {
                for zz in z - r..=z + r {
                    let t = level.get_tile(xx, yy, zz);
                    level.update_neighbors_at(xx, yy, zz, t);
                }
            }
        }
    }
}
