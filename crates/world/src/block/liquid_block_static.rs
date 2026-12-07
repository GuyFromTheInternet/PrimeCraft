//! `world.level.tile.LiquidTileStatic`: still water and lava, which starts flowing when disturbed. Still lava ticks,
//! to set fires above it.

use super::liquid::{liquid_methods, liquid_props, liquid_update_liquid};
use super::{Block, BlockProps, Icon, blocks};
use crate::ids::block as tile;
use crate::level::{Level, LevelSource};
use crate::material::{self, Material};

pub struct LiquidBlockStatic {
    props: BlockProps,
}

impl LiquidBlockStatic {
    pub fn new(id: i32, material: &'static Material) -> Self {
        let mut props = liquid_props(id, material).set_ticking(false);
        if *material == material::LAVA {
            props = props.set_ticking(true);
        }
        LiquidBlockStatic { props }
    }

    /// `setDynamic`: becomes the flowing liquid (the id before) without updates, and flows at its next tick.
    fn set_dynamic(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        let d = level.get_data(x, y, z);
        level.no_neighbor_update = true;
        level.set_tile_and_data_no_update(x, y, z, self.props.id - 1, d);
        level.set_tiles_dirty(x, y, z, x, y, z);
        level.add_to_tick_next_tick(x, y, z, self.props.id - 1, self.get_tick_delay());
        level.no_neighbor_update = false;
    }

    fn is_flammable(&self, level: &Level, x: i32, y: i32, z: i32) -> bool {
        level.get_material(x, y, z).is_flammable()
    }
}

impl Block for LiquidBlockStatic {
    block_props!();
    liquid_methods!();

    fn on_place(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        liquid_update_liquid(self, level, x, y, z);
    }

    /// Lava meeting water hardens; whatever is still here starts flowing.
    fn neighbor_changed(&self, level: &mut Level, x: i32, y: i32, z: i32, _type: i32) {
        liquid_update_liquid(self, level, x, y, z);
        if level.get_tile(x, y, z) == self.props.id {
            self.set_dynamic(level, x, y, z);
        }
    }

    /// Still lava climbs up to two random steps upward through the air, and lights the first air block beside
    /// something flammable; anything that stops movement ends the climb.
    fn tick(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        if *self.props.material != material::LAVA {
            return;
        }
        let (mut x, mut y, mut z) = (x, y, z);
        let h = level.random.next_int_bounded(3);
        for _ in 0..h {
            x += level.random.next_int_bounded(3) - 1;
            y += 1;
            z += level.random.next_int_bounded(3) - 1;
            let t = level.get_tile(x, y, z);
            if t == 0 {
                if self.is_flammable(level, x - 1, y, z)
                    || self.is_flammable(level, x + 1, y, z)
                    || self.is_flammable(level, x, y, z - 1)
                    || self.is_flammable(level, x, y, z + 1)
                    || self.is_flammable(level, x, y - 1, z)
                    || self.is_flammable(level, x, y + 1, z)
                {
                    level.set_tile(x, y, z, tile::FIRE);
                    return;
                }
            } else if blocks().block(t).material().blocks_motion() {
                return;
            }
        }
    }
}
