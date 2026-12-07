//! `world.level.tile.LockedChestTile`: the April-fools locked chest, which glows but does not shine (PrimeCraft's
//! glow is 0), faces away from solid blocks, goes anywhere, and vanishes at its first tick.

use super::{Block, BlockProps, Icon, blocks};
use crate::level::LevelSource;
use crate::material;
use crate::level::Level;

pub struct LockedChestBlock {
    props: BlockProps,
}

const TOP: Icon = Icon::new("chest_top");
const SIDE: Icon = Icon::new("chest_side");
const FRONT: Icon = Icon::new("chest_front");

impl LockedChestBlock {
    pub fn new(id: i32) -> Self {
        LockedChestBlock { props: BlockProps::new(id, &material::WOOD, true) }
    }
}

impl Block for LockedChestBlock {
    block_props!();

    fn may_place(&self, _level: &Level, _x: i32, _y: i32, _z: i32) -> bool {
        true
    }

    fn tick(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        level.set_tile(x, y, z, 0);
    }

    fn get_glow(&self, _level: &dyn LevelSource, _x: i32, _y: i32, _z: i32, _face: i32) -> i32 {
        0
    }

    fn get_texture_at(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32, face: i32) -> Icon {
        if face == 1 || face == 0 {
            return TOP;
        }
        let solid = |t: i32| blocks().solid[(t & 255) as usize];
        let n = level.get_tile(x, y, z - 1);
        let s = level.get_tile(x, y, z + 1);
        let w = level.get_tile(x - 1, y, z);
        let e = level.get_tile(x + 1, y, z);
        let mut lock_dir = 3;
        if solid(n) && !solid(s) {
            lock_dir = 3;
        }
        if solid(s) && !solid(n) {
            lock_dir = 2;
        }
        if solid(w) && !solid(e) {
            lock_dir = 5;
        }
        if solid(e) && !solid(w) {
            lock_dir = 4;
        }
        if face == lock_dir { FRONT } else { SIDE }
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
