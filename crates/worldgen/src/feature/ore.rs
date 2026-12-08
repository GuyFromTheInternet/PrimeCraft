//! A vein of ore, dirt or gravel (Java: `net.minecraft.world.level.levelgen.feature.OreFeature`): a string of blobs
//! along a random line, put into stone only.

use super::Feature;
use pc_core::JavaRandom;
use pc_core::mth;
use pc_world::ids::block;
use pc_world::level::Level;

/// `OreFeature(tile, count)`: `count` is the vein's size.
#[derive(Clone, Copy, Debug)]
pub struct OreFeature {
    tile: i32,
    count: i32,
}

impl OreFeature {
    /// `new OreFeature(tile, count)`.
    pub fn new(tile: i32, count: i32) -> Self {
        Self { tile, count }
    }
}

/// The line's two ends across one axis: Java added the float offset to an int, so the sum is a float.
fn end(base: i32, offset: f32) -> f64 {
    (base as f32 + offset) as f64
}

impl Feature for OreFeature {
    /// The line runs from `(x + 8, z + 8)` both ways; its ends' heights are `y + 2` to `y + 4`.
    fn place(&mut self, level: &mut Level, random: &mut JavaRandom, x: i32, y: i32, z: i32) -> bool {
        let count = self.count;
        let dir = random.next_float() * std::f32::consts::PI;
        let x0 = end(x + 8, mth::sin(dir) * count as f32 / 8.0);
        let x1 = end(x + 8, -(mth::sin(dir) * count as f32 / 8.0));
        let z0 = end(z + 8, mth::cos(dir) * count as f32 / 8.0);
        let z1 = end(z + 8, -(mth::cos(dir) * count as f32 / 8.0));
        let y0 = (y + random.next_int_bounded(3) + 2) as f64;
        let y1 = (y + random.next_int_bounded(3) + 2) as f64;
        for d in 0..=count {
            let xx = x0 + (x1 - x0) * d as f64 / count as f64;
            let yy = y0 + (y1 - y0) * d as f64 / count as f64;
            let zz = z0 + (z1 - z0) * d as f64 / count as f64;
            let ss = random.next_double() * count as f64 / 16.0;
            let s = mth::sin(d as f32 * std::f32::consts::PI / count as f32) + 1.0;
            let r = s as f64 * ss + 1.0;
            let hr = s as f64 * ss + 1.0;
            let xt0 = mth::floor_f64(xx - r / 2.0);
            let yt0 = mth::floor_f64(yy - hr / 2.0);
            let zt0 = mth::floor_f64(zz - r / 2.0);
            let xt1 = mth::floor_f64(xx + r / 2.0);
            let yt1 = mth::floor_f64(yy + hr / 2.0);
            let zt1 = mth::floor_f64(zz + r / 2.0);
            for x2 in xt0..=xt1 {
                let xd = (x2 as f64 + 0.5 - xx) / (r / 2.0);
                if xd * xd < 1.0 {
                    for y2 in yt0..=yt1 {
                        let yd = (y2 as f64 + 0.5 - yy) / (hr / 2.0);
                        if xd * xd + yd * yd < 1.0 {
                            for z2 in zt0..=zt1 {
                                let zd = (z2 as f64 + 0.5 - zz) / (r / 2.0);
                                if xd * xd + yd * yd + zd * zd < 1.0 && level.get_tile(x2, y2, z2) == block::ROCK {
                                    level.set_tile_no_update(x2, y2, z2, self.tile);
                                }
                            }
                        }
                    }
                }
            }
        }
        true
    }
}
