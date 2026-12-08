//! Clay (Java: `net.minecraft.world.level.levelgen.feature.ClayFeature`): the ore vein's shape, turning sand into clay,
//! placed only from a spot in water.

use super::Feature;
use pc_core::JavaRandom;
use pc_core::mth;
use pc_world::ids::block;
use pc_world::level::Level;
use pc_world::material;

/// `ClayFeature(count)`.
#[derive(Clone, Copy, Debug)]
pub struct ClayFeature {
    tile: i32,
    count: i32,
}

impl ClayFeature {
    /// `new ClayFeature(count)`.
    pub fn new(count: i32) -> Self {
        Self { tile: block::CLAY, count }
    }
}

/// The line's two ends across one axis: Java added the float offset to an int, so the sum is a float.
fn end(base: i32, offset: f32) -> f64 {
    (base as f32 + offset) as f64
}

impl Feature for ClayFeature {
    /// As [`super::OreFeature`], except that it tests every block of each blob's box, and draws nothing when the spot
    /// is not water.
    fn place(&mut self, level: &mut Level, random: &mut JavaRandom, x: i32, y: i32, z: i32) -> bool {
        if *level.get_material(x, y, z) != material::WATER {
            return false;
        }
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
            let xt1 = mth::floor_f64(xx + r / 2.0);
            let yt0 = mth::floor_f64(yy - hr / 2.0);
            let yt1 = mth::floor_f64(yy + hr / 2.0);
            let zt0 = mth::floor_f64(zz - r / 2.0);
            let zt1 = mth::floor_f64(zz + r / 2.0);
            for x2 in xt0..=xt1 {
                for y2 in yt0..=yt1 {
                    for z2 in zt0..=zt1 {
                        let xd = (x2 as f64 + 0.5 - xx) / (r / 2.0);
                        let yd = (y2 as f64 + 0.5 - yy) / (hr / 2.0);
                        let zd = (z2 as f64 + 0.5 - zz) / (r / 2.0);
                        if xd * xd + yd * yd + zd * zd < 1.0 && level.get_tile(x2, y2, z2) == block::SAND {
                            level.set_tile_no_update(x2, y2, z2, self.tile);
                        }
                    }
                }
            }
        }
        true
    }
}
