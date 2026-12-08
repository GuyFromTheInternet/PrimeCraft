//! `world.level.tile.LiquidTileDynamic`: flowing water and lava. Each tick a flowing block takes its depth from its
//! neighbours, falls, or spreads sideways toward the nearest way down within four blocks.
//!
//! Java kept `maxCount`, `dist` and `result` in fields of the block. `maxCount` and `dist` are used only within one
//! step and are locals here. `result` is not: `getSpread` returned the field itself, and the tick reads it again
//! before each of the four sides. Under the level's insta-tick (population's springs, WP09), spreading to one side
//! ticks the new liquid at once, inside this tick, and that tick's `getSpread` overwrites the field; the sides left
//! are then taken from the inner tick's answer. So the answer is kept per block, as Java kept it, in thread-local
//! state ([`SPREAD_RESULT`]): a level ticks on one thread, and levels on other threads keep their own.

use super::liquid::{liquid_fizz, liquid_get_depth, liquid_methods, liquid_props, liquid_update_liquid};
use super::{Block, BlockProps, Icon, blocks};
use crate::ids::block as tile;
use crate::level::{Level, LevelSource};
use crate::material::{self, Material};
use std::cell::Cell;

// Java's `result` field of each flowing liquid block, by block id: what its last `getSpread` answered, west, east,
// north and south as the four low bits.
thread_local! {
    // The initializer is const already; the lint misreads the macro, as elsewhere in this crate.
    #[allow(clippy::missing_const_for_thread_local)]
    static SPREAD_RESULT: [Cell<u8>; 256] = const { [const { Cell::new(0) }; 256] };
}

pub struct LiquidBlockDynamic {
    props: BlockProps,
}

impl LiquidBlockDynamic {
    pub fn new(id: i32, material: &'static Material) -> Self {
        let props = liquid_props(id, material);
        LiquidBlockDynamic { props }
    }

    fn get_depth(&self, level: &Level, x: i32, y: i32, z: i32) -> i32 {
        liquid_get_depth(self.props.material, level, x, y, z)
    }

    /// `setStatic`: becomes the still liquid (the next id) without updates.
    fn set_static(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        let d = level.get_data(x, y, z);
        level.set_tile_and_data_no_update(x, y, z, self.props.id + 1, d);
        level.set_tiles_dirty(x, y, z, x, y, z);
        level.send_tile_updated(x, y, z);
    }

    /// `trySpreadTo`: flows into a place it can, washing away (dropping) or, for lava, fizzing at what was there.
    fn try_spread_to(&self, level: &mut Level, x: i32, y: i32, z: i32, neighbor: i32) {
        if self.can_spread_to(level, x, y, z) {
            let old = level.get_tile(x, y, z);
            if old > 0 {
                if *self.props.material == material::LAVA {
                    liquid_fizz(level, x, y, z);
                } else {
                    let data = level.get_data(x, y, z);
                    blocks().block(old).spawn_resources(level, x, y, z, data);
                }
            }
            level.set_tile_and_data(x, y, z, self.props.id, neighbor);
        }
    }

    /// `getSlopeDistance`: the fewest steps (up to 4) from here to a place the liquid could fall from, not stepping
    /// back the way it came (`from`); 1000 if there is none.
    fn get_slope_distance(&self, level: &Level, x: i32, y: i32, z: i32, pass: i32, from: i32) -> i32 {
        let mut lowest = 1000;
        for d in 0..4 {
            if (d != 0 || from != 1) && (d != 1 || from != 0) && (d != 2 || from != 3) && (d != 3 || from != 2) {
                let (xx, yy, zz) = step(x, y, z, d);
                if !self.is_water_blocking(level, xx, yy, zz)
                    && (*level.get_material(xx, yy, zz) != *self.props.material || level.get_data(xx, yy, zz) != 0)
                {
                    if !self.is_water_blocking(level, xx, yy - 1, zz) {
                        return pass;
                    }
                    if pass < 4 {
                        let v = self.get_slope_distance(level, xx, yy, zz, pass + 1, d);
                        if v < lowest {
                            lowest = v;
                        }
                    }
                }
            }
        }
        lowest
    }

    /// `getSpread`: which of the four sides (west, east, north, south) lead soonest to a way down, kept as the block's
    /// `result` ([`Self::spreads`]).
    fn get_spread(&self, level: &Level, x: i32, y: i32, z: i32) {
        let mut dist = [1000; 4];
        for d in 0..4 {
            let (xx, yy, zz) = step(x, y, z, d);
            if !self.is_water_blocking(level, xx, yy, zz)
                && (*level.get_material(xx, yy, zz) != *self.props.material || level.get_data(xx, yy, zz) != 0)
            {
                if !self.is_water_blocking(level, xx, yy - 1, zz) {
                    dist[d as usize] = 0;
                } else {
                    dist[d as usize] = self.get_slope_distance(level, xx, yy, zz, 1, d);
                }
            }
        }
        let mut lowest = dist[0];
        for &v in &dist[1..] {
            if v < lowest {
                lowest = v;
            }
        }
        let mut result = 0;
        for (d, &v) in dist.iter().enumerate() {
            if v == lowest {
                result |= 1 << d;
            }
        }
        SPREAD_RESULT.with(|r| r[self.props.id as usize].set(result));
    }

    /// `result[d]` as it stands now: the last answer of `getSpread` for this block on this thread.
    fn spreads(&self, d: usize) -> bool {
        SPREAD_RESULT.with(|r| r[self.props.id as usize].get() >> d & 1 != 0)
    }

    /// `isWaterBlocking`: doors, signs, ladders and sugar cane hold liquids back, as does anything that stops
    /// movement.
    fn is_water_blocking(&self, level: &Level, x: i32, y: i32, z: i32) -> bool {
        let t = level.get_tile(x, y, z);
        if t == tile::DOOR_WOOD || t == tile::DOOR_IRON || t == tile::SIGN || t == tile::LADDER || t == tile::REEDS {
            return true;
        }
        if t == 0 {
            return false;
        }
        blocks().block(t).material().blocks_motion()
    }

    /// `getHighest`: the shallowest depth so far, counting the sources (`max_count`); falling liquid counts as 0.
    fn get_highest(&self, level: &Level, x: i32, y: i32, z: i32, current: i32, max_count: &mut i32) -> i32 {
        let mut d = self.get_depth(level, x, y, z);
        if d < 0 {
            return current;
        }
        if d == 0 {
            *max_count += 1;
        }
        if d >= 8 {
            d = 0;
        }
        if current >= 0 && d >= current { current } else { d }
    }

    /// `canSpreadTo`: neither this liquid, nor lava, nor something that holds liquids back.
    fn can_spread_to(&self, level: &Level, x: i32, y: i32, z: i32) -> bool {
        let target = level.get_material(x, y, z);
        *target != *self.props.material && *target != material::LAVA && !self.is_water_blocking(level, x, y, z)
    }
}

/// The place one step in direction `d`: west, east, north, south.
fn step(x: i32, y: i32, z: i32, d: i32) -> (i32, i32, i32) {
    match d {
        0 => (x - 1, y, z),
        1 => (x + 1, y, z),
        2 => (x, y, z - 1),
        _ => (x, y, z + 1),
    }
}

impl Block for LiquidBlockDynamic {
    block_props!();
    liquid_methods!();

    /// Flowing liquid takes the depth its neighbours give it (one more than the shallowest; lava two more outside
    /// the Nether), or falling depth under liquid. Two sources beside water on something solid or on still water
    /// make a source. Lava rises only one tick in four. Unchanged it becomes still. Then it falls, or spreads.
    fn tick(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        let mut depth = self.get_depth(level, x, y, z);
        let mut drop_off = 1;
        if *self.props.material == material::LAVA && !level.dimension.ultra_warm {
            drop_off = 2;
        }
        let mut become_static = true;
        if depth > 0 {
            let mut highest = -100;
            let mut max_count = 0;
            highest = self.get_highest(level, x - 1, y, z, highest, &mut max_count);
            highest = self.get_highest(level, x + 1, y, z, highest, &mut max_count);
            highest = self.get_highest(level, x, y, z - 1, highest, &mut max_count);
            highest = self.get_highest(level, x, y, z + 1, highest, &mut max_count);
            let mut new_depth = highest + drop_off;
            if new_depth >= 8 || highest < 0 {
                new_depth = -1;
            }
            if self.get_depth(level, x, y + 1, z) >= 0 {
                let above = self.get_depth(level, x, y + 1, z);
                if above >= 8 {
                    new_depth = above;
                } else {
                    new_depth = above + 8;
                }
            }
            if max_count >= 2 && *self.props.material == material::WATER {
                let below = level.get_material(x, y - 1, z);
                if below.is_solid() || *below == *self.props.material && level.get_data(x, y, z) == 0 {
                    new_depth = 0;
                }
            }
            if *self.props.material == material::LAVA
                && depth < 8
                && new_depth < 8
                && new_depth > depth
                && level.random.next_int_bounded(4) != 0
            {
                new_depth = depth;
                become_static = false;
            }
            if new_depth != depth {
                depth = new_depth;
                if depth < 0 {
                    level.set_tile(x, y, z, 0);
                } else {
                    level.set_data(x, y, z, depth);
                    level.add_to_tick_next_tick(x, y, z, self.props.id, self.get_tick_delay());
                    level.update_neighbors_at(x, y, z, self.props.id);
                }
            } else if become_static {
                self.set_static(level, x, y, z);
            }
        } else {
            self.set_static(level, x, y, z);
        }
        if self.can_spread_to(level, x, y - 1, z) {
            if depth >= 8 {
                level.set_tile_and_data(x, y - 1, z, self.props.id, depth);
            } else {
                level.set_tile_and_data(x, y - 1, z, self.props.id, depth + 8);
            }
        } else if depth >= 0 && (depth == 0 || self.is_water_blocking(level, x, y - 1, z)) {
            self.get_spread(level, x, y, z);
            let mut neighbor = depth + drop_off;
            if depth >= 8 {
                neighbor = 1;
            }
            if neighbor >= 8 {
                return;
            }
            // Each side reads the block's answer as it is by then: an insta-ticked spread may have changed it.
            if self.spreads(0) {
                self.try_spread_to(level, x - 1, y, z, neighbor);
            }
            if self.spreads(1) {
                self.try_spread_to(level, x + 1, y, z, neighbor);
            }
            if self.spreads(2) {
                self.try_spread_to(level, x, y, z - 1, neighbor);
            }
            if self.spreads(3) {
                self.try_spread_to(level, x, y, z + 1, neighbor);
            }
        }
    }

    /// Lava meeting water hardens; liquid still here schedules its first flow.
    fn on_place(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        liquid_update_liquid(self, level, x, y, z);
        if level.get_tile(x, y, z) == self.props.id {
            level.add_to_tick_next_tick(x, y, z, self.props.id, self.get_tick_delay());
        }
    }

    fn neighbor_changed(&self, level: &mut Level, x: i32, y: i32, z: i32, _type: i32) {
        liquid_update_liquid(self, level, x, y, z);
    }
}
