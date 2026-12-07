//! The overworld's caves (Java: `net.minecraft.world.level.levelgen.LargeCaveFeature`), bit-exact: rooms and
//! branching tunnels carved into the raw blocks, which stop short of water and turn to lava below y = 10.
//!
//! The Nether's carver (`LargeHellCaveFeature`) is the same walk with a different liquid and a different carve, so the
//! walk is written once here, as [`add_tunnel`], over a [`Carver`].

use super::LargeFeature;
use crate::ChunkBlocks;
use pc_core::JavaRandom;
use pc_core::mth;
use pc_world::ids::block;
use std::f32::consts::PI as PI_F32;

/// What differs between the overworld's and the Nether's tunnels.
pub(crate) trait Carver {
    /// Whether this block stops a tunnel step from carving at all (water here, lava in the Nether).
    fn is_liquid(block: u8) -> bool;

    /// Carves one column of a tunnel step. `p` is the index of (`x`, `y1`, `z`) in `blocks`, `xd` and `zd` are the
    /// column's offsets from the tunnel's centre in radii.
    fn carve_column(blocks: &mut ChunkBlocks, p: i32, xd: f64, zd: f64, y0: i32, y1: i32, y_cave: f64, y_rad: f64);
}

/// `LargeCaveFeature`.
#[derive(Copy, Clone, Debug, Default)]
pub struct LargeCaveFeature;

impl Carver for LargeCaveFeature {
    fn is_liquid(block: u8) -> bool {
        block as i32 == block::WATER || block as i32 == block::CALM_WATER
    }

    fn carve_column(blocks: &mut ChunkBlocks, p: i32, xd: f64, zd: f64, y0: i32, y1: i32, y_cave: f64, y_rad: f64) {
        let mut p = p;
        let mut has_grass = false;
        if xd * xd + zd * zd < 1.0 {
            let mut i = y1 - 1;
            while i >= y0 {
                let yd = (i as f64 + 0.5 - y_cave) / y_rad;
                // b1.7.3 tests the block one above `i` (p starts at y1, i at y1 - 1): kept.
                if yd > -0.7 && xd * xd + yd * yd + zd * zd < 1.0 {
                    let block = blocks[p as usize] as i32;
                    if block == block::GRASS {
                        has_grass = true;
                    }
                    if block == block::ROCK || block == block::DIRT || block == block::GRASS {
                        if i < 10 {
                            blocks[p as usize] = block::LAVA as u8;
                        } else {
                            blocks[p as usize] = 0;
                            if has_grass && blocks[(p - 1) as usize] as i32 == block::DIRT {
                                blocks[(p - 1) as usize] = block::GRASS as u8;
                            }
                        }
                    }
                }
                p -= 1;
                i -= 1;
            }
        }
    }
}

impl LargeCaveFeature {
    /// `addRoom`: a wide, single-step tunnel.
    fn add_room(
        &self,
        random: &mut JavaRandom,
        x_offs: i32,
        z_offs: i32,
        blocks: &mut ChunkBlocks,
        x_room: f64,
        y_room: f64,
        z_room: f64,
    ) {
        let thickness = 1.0 + random.next_float() * 6.0;
        add_tunnel::<Self>(random, x_offs, z_offs, blocks, x_room, y_room, z_room, thickness, 0.0, 0.0, -1, -1, 0.5);
    }
}

impl LargeFeature for LargeCaveFeature {
    fn add_feature(&self, random: &mut JavaRandom, x: i32, z: i32, x_offs: i32, z_offs: i32, blocks: &mut ChunkBlocks) {
        let n = random.next_int_bounded(40) + 1;
        let n = random.next_int_bounded(n) + 1;
        let mut caves = random.next_int_bounded(n);
        if random.next_int_bounded(15) != 0 {
            caves = 0;
        }
        for _cave in 0..caves {
            let x_cave = x.wrapping_mul(16).wrapping_add(random.next_int_bounded(16)) as f64;
            let n = random.next_int_bounded(120) + 8;
            let y_cave = random.next_int_bounded(n) as f64;
            let z_cave = z.wrapping_mul(16).wrapping_add(random.next_int_bounded(16)) as f64;
            let mut tunnels = 1;
            if random.next_int_bounded(4) == 0 {
                self.add_room(random, x_offs, z_offs, blocks, x_cave, y_cave, z_cave);
                tunnels += random.next_int_bounded(4);
            }
            for _i in 0..tunnels {
                let y_rot = random.next_float() * PI_F32 * 2.0;
                let x_rot = (random.next_float() - 0.5) * 2.0 / 8.0;
                let thickness = random.next_float() * 2.0 + random.next_float();
                add_tunnel::<Self>(
                    random, x_offs, z_offs, blocks, x_cave, y_cave, z_cave, thickness, y_rot, x_rot, 0, 0, 1.0,
                );
            }
        }
    }
}

/// `addTunnel`: walks a tunnel from (`x_cave`, `y_cave`, `z_cave`), carving the part inside chunk
/// (`x_offs`, `z_offs`). `random` is the feature's random; the tunnel draws from its own, seeded from it. A `step` of
/// -1 makes a room: one step at the middle of the walk.
pub(crate) fn add_tunnel<C: Carver>(
    feature_random: &mut JavaRandom,
    x_offs: i32,
    z_offs: i32,
    blocks: &mut ChunkBlocks,
    mut x_cave: f64,
    mut y_cave: f64,
    mut z_cave: f64,
    thickness: f32,
    mut y_rot: f32,
    mut x_rot: f32,
    mut step: i32,
    mut dist: i32,
    y_scale: f64,
) {
    let x_mid = x_offs.wrapping_mul(16).wrapping_add(8) as f64;
    let z_mid = z_offs.wrapping_mul(16).wrapping_add(8) as f64;
    let mut y_rota = 0.0f32;
    let mut x_rota = 0.0f32;
    let mut random = JavaRandom::new(feature_random.next_long());
    if dist <= 0 {
        let max = <LargeCaveFeature as LargeFeature>::RADIUS * 16 - 16;
        dist = max - random.next_int_bounded(max / 4);
    }
    let mut single_step = false;
    if step == -1 {
        step = dist / 2;
        single_step = true;
    }
    let split_point = random.next_int_bounded(dist / 2) + dist / 4;
    let steep = random.next_int_bounded(6) == 0;
    let half_pi = (std::f64::consts::PI / 2.0) as f32;

    while step < dist {
        let rad = 1.5 + (mth::sin(step as f32 * PI_F32 / dist as f32) * thickness * 1.0) as f64;
        let y_rad = rad * y_scale;
        let xc = mth::cos(x_rot);
        let xs = mth::sin(x_rot);
        x_cave += (mth::cos(y_rot) * xc) as f64;
        y_cave += xs as f64;
        z_cave += (mth::sin(y_rot) * xc) as f64;
        if steep {
            x_rot *= 0.92;
        } else {
            x_rot *= 0.7;
        }
        x_rot += x_rota * 0.1;
        y_rot += y_rota * 0.1;
        x_rota *= 0.9;
        y_rota *= 0.75;
        x_rota += (random.next_float() - random.next_float()) * random.next_float() * 2.0;
        y_rota += (random.next_float() - random.next_float()) * random.next_float() * 4.0;
        if !single_step && step == split_point && thickness > 1.0 {
            let t = random.next_float() * 0.5 + 0.5;
            add_tunnel::<C>(
                feature_random,
                x_offs,
                z_offs,
                blocks,
                x_cave,
                y_cave,
                z_cave,
                t,
                y_rot - half_pi,
                x_rot / 3.0,
                step,
                dist,
                1.0,
            );
            let t = random.next_float() * 0.5 + 0.5;
            add_tunnel::<C>(
                feature_random,
                x_offs,
                z_offs,
                blocks,
                x_cave,
                y_cave,
                z_cave,
                t,
                y_rot + half_pi,
                x_rot / 3.0,
                step,
                dist,
                1.0,
            );
            return;
        }

        if single_step || random.next_int_bounded(4) != 0 {
            let x_dist = x_cave - x_mid;
            let z_dist = z_cave - z_mid;
            let remaining = (dist - step) as f64;
            let rr = (thickness + 2.0 + 16.0) as f64;
            if x_dist * x_dist + z_dist * z_dist - remaining * remaining > rr * rr {
                return;
            }

            if !(x_cave < x_mid - 16.0 - rad * 2.0)
                && !(z_cave < z_mid - 16.0 - rad * 2.0)
                && !(x_cave > x_mid + 16.0 + rad * 2.0)
                && !(z_cave > z_mid + 16.0 + rad * 2.0)
            {
                let mut x0 = mth::floor_f64(x_cave - rad).wrapping_sub(x_offs.wrapping_mul(16)).wrapping_sub(1);
                let mut x1 = mth::floor_f64(x_cave + rad).wrapping_sub(x_offs.wrapping_mul(16)).wrapping_add(1);
                let mut y0 = mth::floor_f64(y_cave - y_rad).wrapping_sub(1);
                let mut y1 = mth::floor_f64(y_cave + y_rad).wrapping_add(1);
                let mut z0 = mth::floor_f64(z_cave - rad).wrapping_sub(z_offs.wrapping_mul(16)).wrapping_sub(1);
                let mut z1 = mth::floor_f64(z_cave + rad).wrapping_sub(z_offs.wrapping_mul(16)).wrapping_add(1);
                if x0 < 0 {
                    x0 = 0;
                }
                if x1 > 16 {
                    x1 = 16;
                }
                if y0 < 1 {
                    y0 = 1;
                }
                if y1 > 120 {
                    y1 = 120;
                }
                if z0 < 0 {
                    z0 = 0;
                }
                if z1 > 16 {
                    z1 = 16;
                }

                // Look for liquid on the box's walls. Inside the box only the top and bottom layers are looked at:
                // the loop jumps from just under the top to the bottom.
                let mut detected_water = false;
                let mut xx = x0;
                while !detected_water && xx < x1 {
                    let mut zz = z0;
                    while !detected_water && zz < z1 {
                        let mut yy = y1 + 1;
                        while !detected_water && yy >= y0 - 1 {
                            if yy >= 0 && yy < 128 {
                                let p = ((xx * 16 + zz) * 128 + yy) as usize;
                                if C::is_liquid(blocks[p]) {
                                    detected_water = true;
                                }
                                if yy != y0 - 1 && xx != x0 && xx != x1 - 1 && zz != z0 && zz != z1 - 1 {
                                    yy = y0;
                                }
                            }
                            yy -= 1;
                        }
                        zz += 1;
                    }
                    xx += 1;
                }

                if !detected_water {
                    for x in x0..x1 {
                        let xd = (x.wrapping_add(x_offs.wrapping_mul(16)) as f64 + 0.5 - x_cave) / rad;
                        for z in z0..z1 {
                            let zd = (z.wrapping_add(z_offs.wrapping_mul(16)) as f64 + 0.5 - z_cave) / rad;
                            let p = (x * 16 + z) * 128 + y1;
                            C::carve_column(blocks, p, xd, zd, y0, y1, y_cave, y_rad);
                        }
                    }
                    if single_step {
                        break;
                    }
                }
            }
        }
        step += 1;
    }
}
