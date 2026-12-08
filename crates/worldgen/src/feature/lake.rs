//! A lake of water or lava (Java: `net.minecraft.world.level.levelgen.feature.LakeFeature`): blobs carved in a
//! 16 × 8 × 16 box, filled below half way; a lava lake gets a rim of stone.

use super::Feature;
use pc_core::JavaRandom;
use pc_world::block::blocks;
use pc_world::ids::block;
use pc_world::level::Level;
use pc_world::light::LightLayer;
use pc_world::material;

/// `LakeFeature(tile)`.
#[derive(Clone, Copy, Debug)]
pub struct LakeFeature {
    tile: i32,
}

impl LakeFeature {
    /// `new LakeFeature(tile)`: still water or still lava.
    pub fn new(tile: i32) -> Self {
        Self { tile }
    }
}

/// The box's index: `(x * 16 + z) * 8 + y`.
fn at(x: i32, z: i32, y: i32) -> usize {
    ((x * 16 + z) * 8 + y) as usize
}

/// Whether a cell outside the lake touches it.
fn on_edge(grid: &[bool; 2048], x: i32, z: i32, y: i32) -> bool {
    !grid[at(x, z, y)]
        && (x < 15 && grid[at(x + 1, z, y)]
            || x > 0 && grid[at(x - 1, z, y)]
            || z < 15 && grid[at(x, z + 1, y)]
            || z > 0 && grid[at(x, z - 1, y)]
            || y < 7 && grid[at(x, z, y + 1)]
            || y > 0 && grid[at(x, z, y - 1)])
}

impl Feature for LakeFeature {
    /// The box's corner is 8 west and north of the spot, its floor 4 below the first ground there. It gives up if
    /// liquid touches its upper half or something not solid (and not its own liquid) touches its lower half. Dirt
    /// under the air half becomes grass where sky light reaches it, so this reads the light population has.
    fn place(&mut self, level: &mut Level, random: &mut JavaRandom, x: i32, mut y: i32, z: i32) -> bool {
        let x = x - 8;
        let z = z - 8;
        while y > 0 && level.is_empty_tile(x, y, z) {
            y -= 1;
        }
        y -= 4;
        let mut grid = [false; 2048];
        let spots = random.next_int_bounded(4) + 4;
        for _ in 0..spots {
            let xr = random.next_double() * 6.0 + 3.0;
            let yr = random.next_double() * 4.0 + 2.0;
            let zr = random.next_double() * 6.0 + 3.0;
            let xp = random.next_double() * (16.0 - xr - 2.0) + 1.0 + xr / 2.0;
            let yp = random.next_double() * (8.0 - yr - 4.0) + 2.0 + yr / 2.0;
            let zp = random.next_double() * (16.0 - zr - 2.0) + 1.0 + zr / 2.0;
            for j in 1..15 {
                for k in 1..15 {
                    for l in 1..7 {
                        let xd = (j as f64 - xp) / (xr / 2.0);
                        let yd = (l as f64 - yp) / (yr / 2.0);
                        let zd = (k as f64 - zp) / (zr / 2.0);
                        let d = xd * xd + yd * yd + zd * zd;
                        if d < 1.0 {
                            grid[at(j, k, l)] = true;
                        }
                    }
                }
            }
        }
        for xx in 0..16 {
            for zz in 0..16 {
                for yy in 0..8 {
                    if on_edge(&grid, xx, zz, yy) {
                        let m = level.get_material(x + xx, y + yy, z + zz);
                        if yy >= 4 && m.is_liquid() {
                            return false;
                        }
                        if yy < 4 && !m.is_solid() && level.get_tile(x + xx, y + yy, z + zz) != self.tile {
                            return false;
                        }
                    }
                }
            }
        }
        for i in 0..16 {
            for j in 0..16 {
                for k in 0..8 {
                    if grid[at(i, j, k)] {
                        level.set_tile_no_update(x + i, y + k, z + j, if k >= 4 { 0 } else { self.tile });
                    }
                }
            }
        }
        for i in 0..16 {
            for j in 0..16 {
                for k in 4..8 {
                    if grid[at(i, j, k)]
                        && level.get_tile(x + i, y + k - 1, z + j) == block::DIRT
                        && level.get_brightness_layer(LightLayer::Sky, x + i, y + k, z + j) > 0
                    {
                        level.set_tile_no_update(x + i, y + k - 1, z + j, block::GRASS);
                    }
                }
            }
        }
        if *blocks().material[self.tile as usize] == material::LAVA {
            for i in 0..16 {
                for j in 0..16 {
                    for k in 0..8 {
                        if on_edge(&grid, i, j, k)
                            && (k < 4 || random.next_int_bounded(2) != 0)
                            && level.get_material(x + i, y + k, z + j).is_solid()
                        {
                            level.set_tile_no_update(x + i, y + k, z + j, block::ROCK);
                        }
                    }
                }
            }
        }
        true
    }
}
