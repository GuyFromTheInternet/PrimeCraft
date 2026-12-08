//! The overworld's level source (Java: `net.minecraft.world.level.levelgen.RandomLevelSource`): its terrain, bit-exact
//! to b1.7.3. Population (`postProcess`) is WP09's, and uses the noise and the biome source kept here.

use crate::cave::{LargeCaveFeature, LargeFeature};
use crate::{ChunkBlocks, NoiseScratch, TerrainScratch, new_chunk_blocks, sized};
use pc_core::JavaRandom;
use pc_world::biome::{Biome, BiomeBlock, BiomeSource};
use pc_world::ids::block;
use pc_world::synth::PerlinNoise;

/// `RandomLevelSource`. Immutable: every thread can share one.
#[derive(Clone, Debug)]
pub struct RandomLevelSource {
    seed: i64,
    pub lperlin_noise1: PerlinNoise,
    pub lperlin_noise2: PerlinNoise,
    pub perlin_noise1: PerlinNoise,
    pub perlin_noise2: PerlinNoise,
    pub perlin_noise3: PerlinNoise,
    pub scale_noise: PerlinNoise,
    pub depth_noise: PerlinNoise,
    /// Only population uses it, for the number of trees (MCP's `mobSpawnerNoise`).
    pub forest_noise: PerlinNoise,
    /// The level's biome source (Java read it through `level.getBiomeSource()`).
    pub biome_source: BiomeSource,
    cave_feature: LargeCaveFeature,
}

impl RandomLevelSource {
    /// `new RandomLevelSource(level, seed)`: eight noise generators, made in this order from one random seeded with
    /// the world seed. `biome_source` is the level's.
    ///
    /// Java's random lived on in the source, but every use of it (`getChunk`, `postProcess`) reseeds it first, so its
    /// state after this constructor never shows; population makes its own.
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

    /// `terrainHeight(x, z)` (PrimeCraft, for the Konsent's sites): the height of the bare terrain in a column, before
    /// surfaces, caves and decoration. It is the first air above stone, or -1 where water or ice lies on top.
    ///
    /// Java cached the last chunk's heights in the source; [`Self::terrain_heights`] returns a chunk's heights for the
    /// caller to keep. This makes them afresh each call.
    pub fn terrain_height(&self, x: i32, z: i32) -> i32 {
        let heights = self.terrain_heights(&mut TerrainScratch::new(), x >> 4, z >> 4);
        heights[((x & 15) * 16 + (z & 15)) as usize]
    }

    /// The bare terrain heights of chunk (`xc`, `zc`), as [`Self::terrain_height`] gives them, indexed
    /// `(x & 15) * 16 + (z & 15)`.
    pub fn terrain_heights(&self, scratch: &mut TerrainScratch, xc: i32, zc: i32) -> [i32; 256] {
        let mut blocks = new_chunk_blocks();
        self.biome_source.get_biome_block(&mut scratch.biome_block, xc.wrapping_mul(16), zc.wrapping_mul(16), 16, 16);
        self.prepare_heights(&mut scratch.noise, xc, zc, &mut blocks, &scratch.biome_block);
        let mut heights = [0; 256];
        for lx in 0..16 {
            for lz in 0..16 {
                let mut height = -1;
                for y in (0..128).rev() {
                    let id = blocks[lx << 11 | lz << 7 | y] as i32;
                    if id != 0 {
                        height = if id == block::ROCK { y as i32 + 1 } else { -1 };
                        break;
                    }
                }
                heights[lx * 16 + lz] = height;
            }
        }
        heights
    }

    /// `prepareHeights(xOffs, zOffs, blocks, biomes, temperatures)`: stone where the density noise is positive, water
    /// below y = 64 elsewhere, and ice on top of the water where it is cold. The density is sampled every 4 × 8 × 4
    /// blocks and interpolated between. `climate` is the chunk's biome block: its temperatures and downfalls.
    pub fn prepare_heights(
        &self,
        scratch: &mut NoiseScratch,
        x_offs: i32,
        z_offs: i32,
        blocks: &mut ChunkBlocks,
        climate: &BiomeBlock,
    ) {
        let x_chunks = 4;
        let water_height = 64;
        let x_size = x_chunks + 1;
        let y_size = 17;
        let z_size = x_chunks + 1;
        let temperatures = &climate.temperatures;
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

                            for z in 0..4 {
                                let temp = temperatures[((xc * 4 + x) * 16 + zc * 4 + z) as usize];
                                let mut tile_id = 0;
                                if yc * 8 + y < water_height {
                                    if temp < 0.5 && yc * 8 + y >= water_height - 1 {
                                        tile_id = block::ICE;
                                    } else {
                                        tile_id = block::CALM_WATER;
                                    }
                                }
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

    /// `buildSurfaces(xOffs, zOffs, blocks, biomes)`: bedrock at the bottom, then each column's top layers by biome,
    /// with sand and gravel beaches near sea level and sandstone under sand. `random` was seeded for this chunk.
    pub fn build_surfaces(
        &self,
        scratch: &mut NoiseScratch,
        random: &mut JavaRandom,
        x_offs: i32,
        z_offs: i32,
        blocks: &mut ChunkBlocks,
        biomes: &[&'static Biome],
    ) {
        let water_height = 64;
        let s = 0.03125;
        let (xo, zo) = (x_offs.wrapping_mul(16) as f64, z_offs.wrapping_mul(16) as f64);
        let sand_buffer = sized(&mut scratch.sand_buffer, 256);
        self.perlin_noise2.get_region(sand_buffer, xo, zo, 0.0, 16, 16, 1, s, s, 1.0);
        let gravel_buffer = sized(&mut scratch.gravel_buffer, 256);
        self.perlin_noise2.get_region(gravel_buffer, xo, 109.0134, zo, 16, 1, 16, s, 1.0, s);
        let depth_buffer = sized(&mut scratch.depth_buffer, 256);
        self.perlin_noise3.get_region(depth_buffer, xo, zo, 0.0, 16, 16, 1, s * 2.0, s * 2.0, s * 2.0);
        let (sand_buffer, gravel_buffer, depth_buffer) =
            (&scratch.sand_buffer, &scratch.gravel_buffer, &scratch.depth_buffer);

        for x in 0..16usize {
            for z in 0..16usize {
                let b = biomes[x + z * 16];
                let sand = sand_buffer[x + z * 16] + random.next_double() * 0.2 > 0.0;
                let gravel = gravel_buffer[x + z * 16] + random.next_double() * 0.2 > 3.0;
                let run_depth = (depth_buffer[x + z * 16] / 3.0 + 3.0 + random.next_double() * 0.25) as i32;
                let mut run = -1;
                let mut top = b.top_material;
                let mut material = b.material;

                for y in (0..=127).rev() {
                    let offs = (z * 16 + x) * 128 + y as usize;
                    if y <= random.next_int_bounded(5) {
                        blocks[offs] = block::UNBREAKABLE as u8;
                    } else {
                        let old = blocks[offs] as i32;
                        if old == 0 {
                            run = -1;
                        } else if old == block::ROCK {
                            if run == -1 {
                                if run_depth <= 0 {
                                    top = 0;
                                    material = block::ROCK as u8;
                                } else if y >= water_height - 4 && y <= water_height + 1 {
                                    top = b.top_material;
                                    material = b.material;
                                    if gravel {
                                        top = 0;
                                    }
                                    if gravel {
                                        material = block::GRAVEL as u8;
                                    }
                                    if sand {
                                        top = block::SAND as u8;
                                    }
                                    if sand {
                                        material = block::SAND as u8;
                                    }
                                }
                                if y < water_height && top == 0 {
                                    top = block::CALM_WATER as u8;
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
    }

    /// `getChunk(xOffs, zOffs)`'s terrain: biomes, heights, surfaces and caves. The chunk's biomes, temperatures and
    /// downfalls are left in `scratch.biome_block`.
    pub fn get_chunk(&self, scratch: &mut TerrainScratch, x_offs: i32, z_offs: i32, blocks: &mut ChunkBlocks) {
        self.get_chunk_with(scratch, &mut JavaRandom::new(0), x_offs, z_offs, blocks);
    }

    /// [`Self::get_chunk`] drawing from `random`, which it reseeds first, as Java's did with the source's own random.
    /// Population shares that random (WP09: `crate::population`), so it needs the state the terrain leaves it in.
    pub fn get_chunk_with(
        &self,
        scratch: &mut TerrainScratch,
        random: &mut JavaRandom,
        x_offs: i32,
        z_offs: i32,
        blocks: &mut ChunkBlocks,
    ) {
        random.set_seed(
            (x_offs as i64).wrapping_mul(341873128712).wrapping_add((z_offs as i64).wrapping_mul(132897987541)),
        );
        blocks.fill(0);
        let TerrainScratch { biome_block, noise } = scratch;
        self.biome_source.get_biome_block(biome_block, x_offs.wrapping_mul(16), z_offs.wrapping_mul(16), 16, 16);
        self.prepare_heights(noise, x_offs, z_offs, blocks, biome_block);
        self.build_surfaces(noise, random, x_offs, z_offs, blocks, &biome_block.biomes);
        self.cave_feature.apply(self.seed, x_offs, z_offs, blocks);
    }

    /// `getHeights(buffer, x, y, z, xSize, ySize, zSize)`: the density noise on the coarse grid, into
    /// `scratch.buffer`, from the 3D noises, the scale and depth noises, and the climate.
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
        let s = 684.412;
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
                let mut depth = dr[pp] / 8000.0;
                if depth < 0.0 {
                    depth = -depth * 0.3;
                }
                depth = depth * 3.0 - 2.0;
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
                    depth /= 8.0;
                }
                if scale < 0.0 {
                    scale = 0.0;
                }
                scale += 0.5;
                depth = depth * y_size as f64 / 16.0;
                let y_center = y_size as f64 / 2.0 + depth * 4.0;
                pp += 1;

                for yy in 0..y_size {
                    let mut y_offs = (yy as f64 - y_center) * 12.0 / scale;
                    if y_offs < 0.0 {
                        y_offs *= 4.0;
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
                    val -= y_offs;
                    if yy > y_size - 4 {
                        // A float division in Java (`/ 3.0F`), widened afterwards.
                        let slide = ((yy - (y_size - 4)) as f32 / 3.0) as f64;
                        val = val * (1.0 - slide) + -10.0 * slide;
                    }
                    buffer[p] = val;
                    p += 1;
                }
            }
        }
    }
}
