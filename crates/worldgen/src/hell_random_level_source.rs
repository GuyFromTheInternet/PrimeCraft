//! The Nether's level source (Java: `net.minecraft.world.level.levelgen.HellRandomLevelSource`): its terrain,
//! bit-exact to b1.7.3. Population (`postProcess`) is WP09's.

use crate::cave::{LargeFeature, LargeHellCaveFeature};
use crate::{ChunkBlocks, NoiseScratch, TerrainScratch, sized};
use pc_core::JavaRandom;
use pc_world::ids::block;
use pc_world::synth::PerlinNoise;

/// `Math.cos(xx * Math.PI * 6.0 / 17)` for xx = 0..=16, as HotSpot computes it (raw bits, from
/// `tools/java-ref/TerrainRef.java`). Java's `Math.cos` is not `StrictMath.cos`: for xx = 5 they differ in the last
/// bit, and the platform's `cos` may differ from both. The angles never change, so the JVM's values are kept here and
/// the Nether's terrain does not depend on the platform.
const COS_TABLE: [u64; 17] = [
    0x3ff0000000000000,
    0x3fdc86fa2b2883ce,
    0xbfe348c86ed5f1ba,
    0xbfef7484007faef3,
    0xbfd183b1c61f0d05,
    0x3fe7a5f6075d487f,
    0x3fedd6d000370992,
    0x3fb79ee63259b760,
    0xbfeb34fa910ea3b7,
    0xbfeb34fa910ea3ba,
    0x3fb79ee63259b6ec,
    0x3fedd6d00037098d,
    0x3fe7a5f6075d4889,
    0xbfd183b1c61f0d17,
    0xbfef7484007faef3,
    0xbfe348c86ed5f1df,
    0x3fdc86fa2b2883bb,
];

/// The Java values behind [`COS_TABLE`], for the parity test.
#[doc(hidden)]
pub fn cos_table() -> [f64; 17] {
    COS_TABLE.map(f64::from_bits)
}

/// `HellRandomLevelSource`. Immutable: every thread can share one.
#[derive(Clone, Debug)]
pub struct HellRandomLevelSource {
    seed: i64,
    pub lperlin_noise1: PerlinNoise,
    pub lperlin_noise2: PerlinNoise,
    pub perlin_noise1: PerlinNoise,
    pub perlin_noise2: PerlinNoise,
    pub perlin_noise3: PerlinNoise,
    pub scale_noise: PerlinNoise,
    pub depth_noise: PerlinNoise,
    cave_feature: LargeHellCaveFeature,
}

impl HellRandomLevelSource {
    /// `new HellRandomLevelSource(level, seed)`: seven noise generators, in this order, from one random seeded with
    /// the world seed.
    pub fn new(seed: i64) -> Self {
        let mut random = JavaRandom::new(seed);
        Self {
            seed,
            lperlin_noise1: PerlinNoise::new(&mut random, 16),
            lperlin_noise2: PerlinNoise::new(&mut random, 16),
            perlin_noise1: PerlinNoise::new(&mut random, 8),
            perlin_noise2: PerlinNoise::new(&mut random, 4),
            perlin_noise3: PerlinNoise::new(&mut random, 4),
            scale_noise: PerlinNoise::new(&mut random, 10),
            depth_noise: PerlinNoise::new(&mut random, 16),
            cave_feature: LargeHellCaveFeature,
        }
    }

    /// The world seed.
    pub fn seed(&self) -> i64 {
        self.seed
    }

    /// `prepareHeights(xOffs, zOffs, blocks)`: netherrack where the density is positive, lava below y = 32 elsewhere.
    pub fn prepare_heights(&self, scratch: &mut NoiseScratch, x_offs: i32, z_offs: i32, blocks: &mut ChunkBlocks) {
        let x_chunks = 4;
        let water_height = 32;
        let x_size = x_chunks + 1;
        let y_size = 17;
        let z_size = x_chunks + 1;
        self.get_heights(
            scratch,
            x_offs.wrapping_mul(x_chunks),
            0,
            z_offs.wrapping_mul(x_chunks),
            x_size,
            y_size,
            z_size,
        );
        let buffer = &scratch.buffer;
        let at = |xc: i32, zc: i32, yc: i32| buffer[((xc * z_size + zc) * y_size + yc) as usize];

        for xc in 0..x_chunks {
            for zc in 0..x_chunks {
                for yc in 0..16 {
                    let y_step = 0.125;
                    let mut s0 = at(xc, zc, yc);
                    let mut s1 = at(xc, zc + 1, yc);
                    let mut s2 = at(xc + 1, zc, yc);
                    let mut s3 = at(xc + 1, zc + 1, yc);
                    let s0a = (at(xc, zc, yc + 1) - s0) * y_step;
                    let s1a = (at(xc, zc + 1, yc + 1) - s1) * y_step;
                    let s2a = (at(xc + 1, zc, yc + 1) - s2) * y_step;
                    let s3a = (at(xc + 1, zc + 1, yc + 1) - s3) * y_step;

                    for y in 0..8 {
                        let x_step = 0.25;
                        let mut s02 = s0;
                        let mut s12 = s1;
                        let s0a2 = (s2 - s0) * x_step;
                        let s1a2 = (s3 - s1) * x_step;

                        for x in 0..4 {
                            let mut offs = ((x + xc * 4) << 11 | (zc * 4) << 7 | (yc * 8 + y)) as usize;
                            let step = 128;
                            let z_step = 0.25;
                            let mut val = s02;
                            let vala = (s12 - s02) * z_step;

                            for _z in 0..4 {
                                let mut tile_id = 0;
                                if yc * 8 + y < water_height {
                                    tile_id = block::CALM_LAVA;
                                }
                                if val > 0.0 {
                                    tile_id = block::HELL_ROCK;
                                }
                                blocks[offs] = tile_id as u8;
                                offs += step;
                                val += vala;
                            }
                            s02 += s0a2;
                            s12 += s1a2;
                        }
                        s0 += s0a;
                        s1 += s1a;
                        s2 += s2a;
                        s3 += s3a;
                    }
                }
            }
        }
    }

    /// `buildSurfaces(xOffs, zOffs, blocks)`: bedrock at the top and bottom, and soul sand and gravel near y = 64.
    /// `random` was seeded for this chunk.
    pub fn build_surfaces(
        &self,
        scratch: &mut NoiseScratch,
        random: &mut JavaRandom,
        x_offs: i32,
        z_offs: i32,
        blocks: &mut ChunkBlocks,
    ) {
        let water_height = 64;
        let s = 0.03125;
        let (xo, zo) = (x_offs.wrapping_mul(16) as f64, z_offs.wrapping_mul(16) as f64);
        self.perlin_noise2.get_region(sized(&mut scratch.sand_buffer, 256), xo, zo, 0.0, 16, 16, 1, s, s, 1.0);
        self.perlin_noise2.get_region(sized(&mut scratch.gravel_buffer, 256), xo, 109.0134, zo, 16, 1, 16, s, 1.0, s);
        self.perlin_noise3.get_region(
            sized(&mut scratch.depth_buffer, 256),
            xo,
            zo,
            0.0,
            16,
            16,
            1,
            s * 2.0,
            s * 2.0,
            s * 2.0,
        );
        let (sand_buffer, gravel_buffer, depth_buffer) =
            (&scratch.sand_buffer, &scratch.gravel_buffer, &scratch.depth_buffer);

        for x in 0..16usize {
            for z in 0..16usize {
                let sand = sand_buffer[x + z * 16] + random.next_double() * 0.2 > 0.0;
                let gravel = gravel_buffer[x + z * 16] + random.next_double() * 0.2 > 0.0;
                let run_depth = (depth_buffer[x + z * 16] / 3.0 + 3.0 + random.next_double() * 0.25) as i32;
                let mut run = -1;
                let mut top = block::HELL_ROCK as u8;
                let mut material = block::HELL_ROCK as u8;

                for y in (0..=127).rev() {
                    let offs = (z * 16 + x) * 128 + y as usize;
                    // Bedrock at the top, else at the bottom. Java's two branches are one `||` here: the second
                    // draw still happens only when the first test fails.
                    if y >= 127 - random.next_int_bounded(5) || y <= random.next_int_bounded(5) {
                        blocks[offs] = block::UNBREAKABLE as u8;
                    } else {
                        let old = blocks[offs] as i32;
                        if old == 0 {
                            run = -1;
                        } else if old == block::HELL_ROCK {
                            if run == -1 {
                                if run_depth <= 0 {
                                    top = 0;
                                    material = block::HELL_ROCK as u8;
                                } else if y >= water_height - 4 && y <= water_height + 1 {
                                    top = block::HELL_ROCK as u8;
                                    material = block::HELL_ROCK as u8;
                                    if gravel {
                                        top = block::GRAVEL as u8;
                                    }
                                    if gravel {
                                        material = block::HELL_ROCK as u8;
                                    }
                                    if sand {
                                        top = block::HELL_SAND as u8;
                                    }
                                    if sand {
                                        material = block::HELL_SAND as u8;
                                    }
                                }
                                if y < water_height && top == 0 {
                                    top = block::CALM_LAVA as u8;
                                }
                                run = run_depth;
                                if y >= water_height - 1 {
                                    blocks[offs] = top;
                                } else {
                                    blocks[offs] = material;
                                }
                            } else if run > 0 {
                                run -= 1;
                                blocks[offs] = material;
                            }
                        }
                    }
                }
            }
        }
    }

    /// `getChunk(x, z)`'s terrain: heights, surfaces and caves. The Nether has no biome block to compute.
    pub fn get_chunk(&self, scratch: &mut TerrainScratch, x: i32, z: i32, blocks: &mut ChunkBlocks) {
        self.get_chunk_with(scratch, &mut JavaRandom::new(0), x, z, blocks);
    }

    /// [`Self::get_chunk`] drawing from `random`, which it reseeds first, as Java's did with the source's own random.
    /// The Nether's population goes on drawing from it where the terrain left off (WP09: `crate::population`).
    pub fn get_chunk_with(
        &self,
        scratch: &mut TerrainScratch,
        random: &mut JavaRandom,
        x: i32,
        z: i32,
        blocks: &mut ChunkBlocks,
    ) {
        random.set_seed((x as i64).wrapping_mul(341873128712).wrapping_add((z as i64).wrapping_mul(132897987541)));
        blocks.fill(0);
        self.prepare_heights(&mut scratch.noise, x, z, blocks);
        self.build_surfaces(&mut scratch.noise, random, x, z, blocks);
        self.cave_feature.apply(self.seed, x, z, blocks);
    }

    /// `getHeights(buffer, x, y, z, xSize, ySize, zSize)`: the density on the coarse grid, into `scratch.buffer`. The
    /// Nether's density falls off towards the top and bottom along a cosine.
    pub fn get_heights(
        &self,
        scratch: &mut NoiseScratch,
        x: i32,
        y: i32,
        z: i32,
        x_size: i32,
        y_size: i32,
        z_size: i32,
    ) {
        let s = 684.412;
        let hs = 2053.236;
        let n2 = (x_size * z_size) as usize;
        let n3 = (x_size * y_size * z_size) as usize;
        let NoiseScratch { buffer, pnr, ar, br, sr, dr, .. } = scratch;
        let (sr, dr) = (sized(sr, n2), sized(dr, n2));
        let (pnr, ar, br) = (sized(pnr, n3), sized(ar, n3), sized(br, n3));
        let buffer = sized(buffer, n3);
        let (xd, yd, zd) = (x as f64, y as f64, z as f64);
        self.scale_noise.get_region(sr, xd, yd, zd, x_size, 1, z_size, 1.0, 0.0, 1.0);
        self.depth_noise.get_region(dr, xd, yd, zd, x_size, 1, z_size, 100.0, 0.0, 100.0);
        self.perlin_noise1.get_region(pnr, xd, yd, zd, x_size, y_size, z_size, s / 80.0, hs / 60.0, s / 80.0);
        self.lperlin_noise1.get_region(ar, xd, yd, zd, x_size, y_size, z_size, s, hs, s);
        self.lperlin_noise2.get_region(br, xd, yd, zd, x_size, y_size, z_size, s, hs, s);
        let mut p = 0usize;
        let mut pp = 0usize;

        // Always 17 values: ySize is fixed, and so are the angles of the cosine.
        assert_eq!(y_size, 17, "the Nether's height grid has 17 rows");
        let mut yoffs = [0.0f64; 17];
        for xx in 0..y_size {
            yoffs[xx as usize] = f64::from_bits(COS_TABLE[xx as usize]) * 2.0;
            let mut dd = xx as f64;
            if xx > y_size / 2 {
                dd = (y_size - 1 - xx) as f64;
            }
            if dd < 4.0 {
                dd = 4.0 - dd;
                yoffs[xx as usize] -= dd * dd * dd * 10.0;
            }
        }

        for _zz in 0..x_size {
            for _i in 0..z_size {
                let mut scale = (sr[pp] + 256.0) / 512.0;
                if scale > 1.0 {
                    scale = 1.0;
                }
                let target = 0.0;
                let mut depth = dr[pp] / 8000.0;
                if depth < 0.0 {
                    depth = -depth;
                }
                depth = depth * 3.0 - 3.0;
                if depth < 0.0 {
                    depth /= 2.0;
                    if depth < -1.0 {
                        depth = -1.0;
                    }
                    depth /= 1.4;
                    depth /= 2.0;
                    scale = 0.0;
                } else {
                    if depth > 1.0 {
                        depth = 1.0;
                    }
                    depth /= 6.0;
                }
                scale += 0.5;
                depth = depth * y_size as f64 / 16.0;
                // b1.7.3 computes scale and depth here and then never uses them.
                let _ = (scale, depth);
                pp += 1;

                for yy in 0..y_size {
                    let y_offs = yoffs[yy as usize];
                    let bb = ar[p] / 512.0;
                    let cc = br[p] / 512.0;
                    let v = (pnr[p] / 10.0 + 1.0) / 2.0;
                    let mut val = if v < 0.0 {
                        bb
                    } else if v > 1.0 {
                        cc
                    } else {
                        bb + (cc - bb) * v
                    };
                    val -= y_offs;
                    if yy > y_size - 4 {
                        let slide = ((yy - (y_size - 4)) as f32 / 3.0) as f64;
                        val = val * (1.0 - slide) + -10.0 * slide;
                    }
                    if (yy as f64) < target {
                        let mut slide = (target - yy as f64) / 4.0;
                        if slide < 0.0 {
                            slide = 0.0;
                        }
                        if slide > 1.0 {
                            slide = 1.0;
                        }
                        val = val * (1.0 - slide) + -10.0 * slide;
                    }
                    buffer[p] = val;
                    p += 1;
                }
            }
        }
    }
}
