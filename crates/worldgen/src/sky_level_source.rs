//! The sky dimension's level source (Java: `net.minecraft.world.level.levelgen.SkyLevelSource`): islands of stone in
//! the void, bit-exact to b1.7.3. Population (`postProcess`) is WP09's.

use crate::cave::{LargeCaveFeature, LargeFeature};
use crate::{ChunkBlocks, NoiseScratch, TerrainScratch, sized};
use pc_core::JavaRandom;
use pc_world::biome::{Biome, BiomeBlock, BiomeSource};
use pc_world::ids::block;
use pc_world::synth::PerlinNoise;

/// `SkyLevelSource`. Immutable: every thread can share one.
#[derive(Clone, Debug)]
pub struct SkyLevelSource {
    seed: i64,
    pub lperlin_noise1: PerlinNoise,
    pub lperlin_noise2: PerlinNoise,
    pub perlin_noise1: PerlinNoise,
    pub perlin_noise2: PerlinNoise,
    pub perlin_noise3: PerlinNoise,
    pub scale_noise: PerlinNoise,
    pub depth_noise: PerlinNoise,
    /// Only population uses it, for the number of trees.
    pub forest_noise: PerlinNoise,
    /// The level's biome source: the sky dimension's fixed one.
    pub biome_source: BiomeSource,
    cave_feature: LargeCaveFeature,
}

impl SkyLevelSource {
    /// `new SkyLevelSource(level, seed)`: the overworld's eight noise generators, in the same order.
    pub fn new(seed: i64, biome_source: BiomeSource) -> Self {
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
            forest_noise: PerlinNoise::new(&mut random, 8),
            biome_source,
            cave_feature: LargeCaveFeature,
        }
    }

    /// The world seed.
    pub fn seed(&self) -> i64 {
        self.seed
    }

    /// `prepareHeights(xOffs, zOffs, blocks, biomes, temperatures)`: stone where the density is positive, air
    /// elsewhere. The density is sampled every 8 × 4 × 8 blocks and interpolated between.
    pub fn prepare_heights(
        &self,
        scratch: &mut NoiseScratch,
        x_offs: i32,
        z_offs: i32,
        blocks: &mut ChunkBlocks,
        climate: &BiomeBlock,
    ) {
        let x_chunks = 2;
        let x_size = x_chunks + 1;
        let y_size = 33;
        let z_size = x_chunks + 1;
        self.get_heights(
            scratch,
            x_offs.wrapping_mul(x_chunks),
            0,
            z_offs.wrapping_mul(x_chunks),
            x_size,
            y_size,
            z_size,
            &climate.temperatures,
            &climate.downfalls,
        );
        let buffer = &scratch.buffer;
        let at = |xc: i32, zc: i32, yc: i32| buffer[((xc * z_size + zc) * y_size + yc) as usize];

        for xc in 0..x_chunks {
            for zc in 0..x_chunks {
                for yc in 0..32 {
                    let y_step = 0.25;
                    let mut s0 = at(xc, zc, yc);
                    let mut s1 = at(xc, zc + 1, yc);
                    let mut s2 = at(xc + 1, zc, yc);
                    let mut s3 = at(xc + 1, zc + 1, yc);
                    let s0a = (at(xc, zc, yc + 1) - s0) * y_step;
                    let s1a = (at(xc, zc + 1, yc + 1) - s1) * y_step;
                    let s2a = (at(xc + 1, zc, yc + 1) - s2) * y_step;
                    let s3a = (at(xc + 1, zc + 1, yc + 1) - s3) * y_step;

                    for y in 0..4 {
                        let x_step = 0.125;
                        let mut s02 = s0;
                        let mut s12 = s1;
                        let s0a2 = (s2 - s0) * x_step;
                        let s1a2 = (s3 - s1) * x_step;

                        for x in 0..8 {
                            let mut offs = ((x + xc * 8) << 11 | (zc * 8) << 7 | (yc * 4 + y)) as usize;
                            let step = 128;
                            let z_step = 0.125;
                            let mut val = s02;
                            let vala = (s12 - s02) * z_step;

                            for _z in 0..8 {
                                let mut tile_id = 0;
                                if val > 0.0 {
                                    tile_id = block::ROCK;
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

    /// `buildSurfaces(xOffs, zOffs, blocks, biomes)`: each island's top layers by biome. The sand and gravel noise
    /// are computed as in the overworld and then not used. `random` was seeded for this chunk.
    pub fn build_surfaces(
        &self,
        scratch: &mut NoiseScratch,
        random: &mut JavaRandom,
        x_offs: i32,
        z_offs: i32,
        blocks: &mut ChunkBlocks,
        biomes: &[&'static Biome],
    ) {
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
        let depth_buffer = &scratch.depth_buffer;

        for x in 0..16usize {
            for z in 0..16usize {
                let b = biomes[x + z * 16];
                let run_depth = (depth_buffer[x + z * 16] / 3.0 + 3.0 + random.next_double() * 0.25) as i32;
                let mut run = -1;
                let mut top = b.top_material;
                let mut material = b.material;

                for y in (0..=127).rev() {
                    let offs = (z * 16 + x) * 128 + y as usize;
                    let old = blocks[offs] as i32;
                    if old == 0 {
                        run = -1;
                    } else if old == block::ROCK {
                        if run == -1 {
                            if run_depth <= 0 {
                                top = 0;
                                material = block::ROCK as u8;
                            }
                            run = run_depth;
                            // `y >= 0` always holds: the top block is always placed (b1.7.3).
                            if y >= 0 {
                                blocks[offs] = top;
                            } else {
                                blocks[offs] = material;
                            }
                        } else if run > 0 {
                            run -= 1;
                            blocks[offs] = material;
                            if run == 0 && material as i32 == block::SAND {
                                run = random.next_int_bounded(4);
                                material = block::SAND_STONE as u8;
                            }
                        }
                    }
                }
            }
        }
    }

    /// `getChunk(x, z)`'s terrain: biomes, heights, surfaces and caves. The chunk's biomes, temperatures and
    /// downfalls are left in `scratch.biome_block`.
    pub fn get_chunk(&self, scratch: &mut TerrainScratch, x: i32, z: i32, blocks: &mut ChunkBlocks) {
        self.get_chunk_with(scratch, &mut JavaRandom::new(0), x, z, blocks);
    }

    /// [`Self::get_chunk`] drawing from `random`, which it reseeds first, as Java's did with the source's own random.
    /// Population shares that random (WP09: `crate::population`), so it needs the state the terrain leaves it in.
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
        let TerrainScratch { biome_block, noise } = scratch;
        self.biome_source.get_biome_block(biome_block, x.wrapping_mul(16), z.wrapping_mul(16), 16, 16);
        self.prepare_heights(noise, x, z, blocks, biome_block);
        self.build_surfaces(noise, random, x, z, blocks, &biome_block.biomes);
        self.cave_feature.apply(self.seed, x, z, blocks);
    }

    /// `getHeights(buffer, x, y, z, xSize, ySize, zSize)`: the density on the coarse grid, into `scratch.buffer`. It
    /// falls off towards the top and the bottom of the world, which leaves islands.
    pub fn get_heights(
        &self,
        scratch: &mut NoiseScratch,
        x: i32,
        y: i32,
        z: i32,
        x_size: i32,
        y_size: i32,
        z_size: i32,
        temperatures: &[f64],
        downfalls: &[f64],
    ) {
        let mut s = 684.412;
        let hs = 684.412;
        let n2 = (x_size * z_size) as usize;
        let n3 = (x_size * y_size * z_size) as usize;
        let NoiseScratch { buffer, pnr, ar, br, sr, dr, .. } = scratch;
        let (sr, dr) = (sized(sr, n2), sized(dr, n2));
        let (pnr, ar, br) = (sized(pnr, n3), sized(ar, n3), sized(br, n3));
        let buffer = sized(buffer, n3);
        let (xd, yd, zd) = (x as f64, y as f64, z as f64);
        self.scale_noise.get_region_2d(sr, x, z, x_size, z_size, 1.121, 1.121, 0.5);
        self.depth_noise.get_region_2d(dr, x, z, x_size, z_size, 200.0, 200.0, 0.5);
        s *= 2.0;
        self.perlin_noise1.get_region(pnr, xd, yd, zd, x_size, y_size, z_size, s / 80.0, hs / 160.0, s / 80.0);
        self.lperlin_noise1.get_region(ar, xd, yd, zd, x_size, y_size, z_size, s, hs, s);
        self.lperlin_noise2.get_region(br, xd, yd, zd, x_size, y_size, z_size, s, hs, s);
        let mut p = 0usize;
        let mut pp = 0usize;
        let w_scale = 16 / x_size;

        for xx in 0..x_size {
            let xp = xx * w_scale + w_scale / 2;
            for zz in 0..z_size {
                let zp = zz * w_scale + w_scale / 2;
                let temperature = temperatures[(xp * 16 + zp) as usize];
                let downfall = downfalls[(xp * 16 + zp) as usize] * temperature;
                let mut dd = 1.0 - downfall;
                dd *= dd;
                dd *= dd;
                dd = 1.0 - dd;
                let mut scale = (sr[pp] + 256.0) / 512.0;
                scale *= dd;
                if scale > 1.0 {
                    scale = 1.0;
                }
                // b1.7.3 works the depth out and then sets it to zero: only the scale counts here.
                let mut depth = dr[pp] / 8000.0;
                if depth < 0.0 {
                    depth = -depth * 0.3;
                }
                depth = depth * 3.0 - 2.0;
                if depth > 1.0 {
                    depth = 1.0;
                }
                depth /= 8.0;
                let _ = depth;
                if scale < 0.0 {
                    scale = 0.0;
                }
                scale += 0.5;
                pp += 1;
                let y_center = y_size as f64 / 2.0;

                for yy in 0..y_size {
                    let mut y_offs = (yy as f64 - y_center) * 8.0 / scale;
                    if y_offs < 0.0 {
                        y_offs *= -1.0;
                    }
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
                    let _ = y_offs;
                    val -= 8.0;
                    let mut slide_height = 32;
                    if yy > y_size - slide_height {
                        // Float divisions in Java (`/ (slideHeight - 1.0F)`), widened afterwards.
                        let slide = ((yy - (y_size - slide_height)) as f32 / (slide_height as f32 - 1.0)) as f64;
                        val = val * (1.0 - slide) + -30.0 * slide;
                    }
                    slide_height = 8;
                    if yy < slide_height {
                        let slide = ((slide_height - yy) as f32 / (slide_height as f32 - 1.0)) as f64;
                        val = val * (1.0 - slide) + -30.0 * slide;
                    }
                    buffer[p] = val;
                    p += 1;
                }
            }
        }
    }
}
