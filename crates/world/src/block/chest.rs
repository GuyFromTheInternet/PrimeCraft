//! `world.level.tile.ChestTile`: the chest, single or double, facing away from solid blocks. Its random lives in the
//! level's [`crate::level::BlockRuntime`]; opening and dropping its contents are WP05's.

use super::entity::{entity_tile_methods, entity_tile_props};
use super::{Block, BlockProps, Icon, blocks};
use crate::level::LevelSource;
use crate::material;

pub struct ChestBlock {
    props: BlockProps,
}

const TOP: Icon = Icon::new("chest_top");
const SIDE: Icon = Icon::new("chest_side");
const FRONT: Icon = Icon::new("chest_front");

impl ChestBlock {
    pub fn new(id: i32) -> Self {
        ChestBlock { props: entity_tile_props(id, &material::WOOD, true) }
    }

    fn get_double_icon(front: bool, left: bool) -> Icon {
        match (front, left) {
            (true, true) => Icon::new("chest_double_front_left"),
            (true, false) => Icon::new("chest_double_front_right"),
            (false, true) => Icon::new("chest_double_back_left"),
            (false, false) => Icon::new("chest_double_back_right"),
        }
    }
}

impl Block for ChestBlock {
    block_props!();
    entity_tile_methods!("Chest");

    fn get_texture_at(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32, face: i32) -> Icon {
        if face == 1 || face == 0 {
            return TOP;
        }
        let solid = |t: i32| blocks().solid[(t & 255) as usize];
        let id = self.props.id;
        let tile = level.get_tile(x, y, z - 1);
        let s = level.get_tile(x, y, z + 1);
        let w = level.get_tile(x - 1, y, z);
        let e = level.get_tile(x + 1, y, z);
        if tile != id && s != id {
            if w != id && e != id {
                let mut facing = 3;
                if solid(tile) && !solid(s) {
                    facing = 3;
                }
                if solid(s) && !solid(tile) {
                    facing = 2;
                }
                if solid(w) && !solid(e) {
                    facing = 5;
                }
                if solid(e) && !solid(w) {
                    facing = 4;
                }
                if face == facing { FRONT } else { SIDE }
            } else if face != 4 && face != 5 {
                let mut offs = 0;
                if w == id {
                    offs = -1;
                }
                let n2 = level.get_tile(if w == id { x - 1 } else { x + 1 }, y, z - 1);
                let s2 = level.get_tile(if w == id { x - 1 } else { x + 1 }, y, z + 1);
                if face == 3 {
                    offs = -1 - offs;
                }
                let mut facing = 3;
                if (solid(tile) || solid(n2)) && !solid(s) && !solid(s2) {
                    facing = 3;
                }
                if (solid(s) || solid(s2)) && !solid(tile) && !solid(n2) {
                    facing = 2;
                }
                Self::get_double_icon(face == facing, offs == -1)
            } else {
                SIDE
            }
        } else if face != 2 && face != 3 {
            let mut offs = 0;
            if tile == id {
                offs = -1;
            }
            let w2 = level.get_tile(x - 1, y, if tile == id { z - 1 } else { z + 1 });
            let e2 = level.get_tile(x + 1, y, if tile == id { z - 1 } else { z + 1 });
            if face == 4 {
                offs = -1 - offs;
            }
            let mut facing = 5;
            if (solid(w) || solid(w2)) && !solid(e) && !solid(e2) {
                facing = 5;
            }
            if (solid(e) || solid(e2)) && !solid(w) && !solid(w2) {
                facing = 4;
            }
            Self::get_double_icon(face == facing, offs == -1)
        } else {
            SIDE
        }
    }

    fn get_texture(&self, face: i32) -> Icon {
        if face == 1 || face == 0 {
            TOP
        } else if face == 3 {
            FRONT
        } else {
            SIDE
        }
    }
}
