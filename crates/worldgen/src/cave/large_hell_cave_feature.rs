//! The Nether's caves (Java: `net.minecraft.world.level.levelgen.LargeHellCaveFeature`), bit-exact: fewer, wider and
//! flatter tunnels than the overworld's, which stop short of lava and carve netherrack.

use super::LargeFeature;
use super::large_cave_feature::{Carver, add_tunnel};
use crate::ChunkBlocks;
use pc_core::JavaRandom;
use pc_world::ids::block;
use std::f32::consts::PI as PI_F32;

/// `LargeHellCaveFeature`.
#[derive(Copy, Clone, Debug, Default)]
pub struct LargeHellCaveFeature;

impl Carver for LargeHellCaveFeature {
    fn is_liquid(block: u8) -> bool {
        block as i32 == block::LAVA || block as i32 == block::CALM_LAVA
    }

    fn carve_column(blocks: &mut ChunkBlocks, p: i32, xd: f64, zd: f64, y0: i32, y1: i32, y_cave: f64, y_rad: f64) {
        // Unlike the overworld's, no test of the column against the circle first.
        let mut p = p;
        let mut i = y1 - 1;
        while i >= y0 {
            let yd = (i as f64 + 0.5 - y_cave) / y_rad;
            if yd > -0.7 && xd * xd + yd * yd + zd * zd < 1.0 {
                let block = blocks[p as usize] as i32;
                if block == block::HELL_ROCK || block == block::DIRT || block == block::GRASS {
                    blocks[p as usize] = 0;
                }
            }
            p -= 1;
            i -= 1;
        }
    }
}

impl LargeHellCaveFeature {
    /// `addRoom`.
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

impl LargeFeature for LargeHellCaveFeature {
    fn add_feature(&self, random: &mut JavaRandom, x: i32, z: i32, x_offs: i32, z_offs: i32, blocks: &mut ChunkBlocks) {
        let n = random.next_int_bounded(10) + 1;
        let n = random.next_int_bounded(n) + 1;
        let mut caves = random.next_int_bounded(n);
        if random.next_int_bounded(5) != 0 {
            caves = 0;
        }
        for _cave in 0..caves {
            let x_cave = x.wrapping_mul(16).wrapping_add(random.next_int_bounded(16)) as f64;
            let y_cave = random.next_int_bounded(128) as f64;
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
                    random,
                    x_offs,
                    z_offs,
                    blocks,
                    x_cave,
                    y_cave,
                    z_cave,
                    thickness * 2.0,
                    y_rot,
                    x_rot,
                    0,
                    0,
                    0.5,
                );
            }
        }
    }
}
