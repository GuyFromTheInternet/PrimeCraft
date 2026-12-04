package net.minecraft.world.level.levelgen;

import java.util.Random;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.biome.Biome;
import net.minecraft.world.level.chunk.ChunkSource;
import net.minecraft.world.level.chunk.LevelChunk;
import net.minecraft.world.level.levelgen.feature.CactusFeature;
import net.minecraft.world.level.levelgen.feature.ClayFeature;
import net.minecraft.world.level.levelgen.feature.DeadBushFeature;
import net.minecraft.world.level.levelgen.feature.Feature;
import net.minecraft.world.level.levelgen.feature.FlowerFeature;
import net.minecraft.world.level.levelgen.feature.LakeFeature;
import net.minecraft.world.level.levelgen.feature.MonsterRoomFeature;
import net.minecraft.world.level.levelgen.feature.OreFeature;
import net.minecraft.world.level.levelgen.feature.PumpkinFeature;
import net.minecraft.world.level.levelgen.feature.ReedsFeature;
import net.minecraft.world.level.levelgen.feature.SpringFeature;
import net.minecraft.world.level.levelgen.feature.TallgrassFeature;
import net.minecraft.world.level.levelgen.structure.KonsentSites;
import net.minecraft.world.level.levelgen.synth.PerlinNoise;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.SandTile;
import net.minecraft.world.level.tile.Tile;
import util.ProgressListener;

public class RandomLevelSource implements ChunkSource {
    private Random random;
    private PerlinNoise lperlinNoise1;
    private PerlinNoise lperlinNoise2;
    private PerlinNoise perlinNoise1;
    private PerlinNoise perlinNoise2;
    private PerlinNoise perlinNoise3;
    public PerlinNoise scaleNoise;
    public PerlinNoise depthNoise;
    public PerlinNoise forestNoise;
    private Level level;
    private double[] buffer;
    private double[] sandBuffer = new double[256];
    private double[] gravelBuffer = new double[256];
    private double[] depthBuffer = new double[256];
    private LargeFeature caveFeature = new LargeCaveFeature();
    private Biome[] biomes;
    double[] pnr;
    double[] ar;
    double[] br;
    double[] sr;
    double[] dr;
    int[][] waterDepths = new int[32][32];
    private double[] temperatures;
    private final KonsentSites konsentSites;
    private int[] terrainHeights;
    private int terrainHeightsX;
    private int terrainHeightsZ;

    public RandomLevelSource(Level level, long seed) {
        this.level = level;
        this.random = new Random(seed);
        this.lperlinNoise1 = new PerlinNoise(this.random, 16);
        this.lperlinNoise2 = new PerlinNoise(this.random, 16);
        this.perlinNoise1 = new PerlinNoise(this.random, 8);
        this.perlinNoise2 = new PerlinNoise(this.random, 4);
        this.perlinNoise3 = new PerlinNoise(this.random, 4);
        this.scaleNoise = new PerlinNoise(this.random, 10);
        this.depthNoise = new PerlinNoise(this.random, 16);
        this.forestNoise = new PerlinNoise(this.random, 8);
        this.konsentSites = new KonsentSites(level, this);
    }

    /**
     * The height of the bare terrain in a column, before surfaces, caves and decoration: the first air above solid
     * ground, or -1 where water or ice lies on top. Depends on the seed alone, so it can be asked of chunks that do not
     * exist yet.
     */
    public int terrainHeight(int x, int z) {
        int xc = x >> 4;
        int zc = z >> 4;
        if (this.terrainHeights == null || xc != this.terrainHeightsX || zc != this.terrainHeightsZ) {
            byte[] blocks = new byte[32768];
            Biome[] biomes = this.level.getBiomeSource().getBiomeBlock(null, xc * 16, zc * 16, 16, 16);
            this.prepareHeights(xc, zc, blocks, biomes, this.level.getBiomeSource().temperatures);
            int[] heights = new int[256];
            for (int lx = 0; lx < 16; lx++) {
                for (int lz = 0; lz < 16; lz++) {
                    int height = -1;
                    for (int y = 127; y >= 0; y--) {
                        int id = blocks[lx << 11 | lz << 7 | y];
                        if (id != 0) {
                            height = id == Tile.rock.id ? y + 1 : -1;
                            break;
                        }
                    }

                    heights[lx * 16 + lz] = height;
                }
            }

            this.terrainHeights = heights;
            this.terrainHeightsX = xc;
            this.terrainHeightsZ = zc;
        }

        return this.terrainHeights[(x & 15) * 16 + (z & 15)];
    }

    public void prepareHeights(int xOffs, int zOffs, byte[] blocks, Biome[] biomes, double[] temperatures) {
        byte xChunks = 4;
        byte waterHeight = 64;
        int xSize = xChunks + 1;
        byte ySize = 17;
        int zSize = xChunks + 1;
        this.buffer = this.getHeights(this.buffer, xOffs * xChunks, 0, zOffs * xChunks, xSize, ySize, zSize);

        for (int xc = 0; xc < xChunks; xc++) {
            for (int zc = 0; zc < xChunks; zc++) {
                for (int yc = 0; yc < 16; yc++) {
                    double yStep = 0.125;
                    double s0 = this.buffer[((xc + 0) * zSize + zc + 0) * ySize + yc + 0];
                    double s1 = this.buffer[((xc + 0) * zSize + zc + 1) * ySize + yc + 0];
                    double s2 = this.buffer[((xc + 1) * zSize + zc + 0) * ySize + yc + 0];
                    double s3 = this.buffer[((xc + 1) * zSize + zc + 1) * ySize + yc + 0];
                    double s0a = (this.buffer[((xc + 0) * zSize + zc + 0) * ySize + yc + 1] - s0) * yStep;
                    double s1a = (this.buffer[((xc + 0) * zSize + zc + 1) * ySize + yc + 1] - s1) * yStep;
                    double s2a = (this.buffer[((xc + 1) * zSize + zc + 0) * ySize + yc + 1] - s2) * yStep;
                    double s3a = (this.buffer[((xc + 1) * zSize + zc + 1) * ySize + yc + 1] - s3) * yStep;

                    for (int y = 0; y < 8; y++) {
                        double xStep = 0.25;
                        double s02 = s0;
                        double s12 = s1;
                        double s0a2 = (s2 - s0) * xStep;
                        double s1a2 = (s3 - s1) * xStep;

                        for (int x = 0; x < 4; x++) {
                            int offs = x + xc * 4 << 11 | 0 + zc * 4 << 7 | yc * 8 + y;
                            short step = 128;
                            double zStep = 0.25;
                            double val = s02;
                            double vala = (s12 - s02) * zStep;

                            for (int z = 0; z < 4; z++) {
                                double temp = temperatures[(xc * 4 + x) * 16 + zc * 4 + z];
                                int tileId = 0;
                                if (yc * 8 + y < waterHeight) {
                                    if (temp < 0.5 && yc * 8 + y >= waterHeight - 1) {
                                        tileId = Tile.ice.id;
                                    } else {
                                        tileId = Tile.calmWater.id;
                                    }
                                }

                                if (val > 0.0) {
                                    tileId = Tile.rock.id;
                                }

                                blocks[offs] = (byte)tileId;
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

    public void buildSurfaces(int xOffs, int zOffs, byte[] blocks, Biome[] biomes) {
        byte waterHeight = 64;
        double s = 0.03125;
        this.sandBuffer = this.perlinNoise2.getRegion(this.sandBuffer, xOffs * 16, zOffs * 16, 0.0, 16, 16, 1, s, s, 1.0);
        this.gravelBuffer = this.perlinNoise2.getRegion(this.gravelBuffer, xOffs * 16, 109.0134, zOffs * 16, 16, 1, 16, s, 1.0, s);
        this.depthBuffer = this.perlinNoise3.getRegion(this.depthBuffer, xOffs * 16, zOffs * 16, 0.0, 16, 16, 1, s * 2.0, s * 2.0, s * 2.0);

        for (int x = 0; x < 16; x++) {
            for (int z = 0; z < 16; z++) {
                Biome b = biomes[x + z * 16];
                boolean sand = this.sandBuffer[x + z * 16] + this.random.nextDouble() * 0.2 > 0.0;
                boolean gravel = this.gravelBuffer[x + z * 16] + this.random.nextDouble() * 0.2 > 3.0;
                int runDepth = (int)(this.depthBuffer[x + z * 16] / 3.0 + 3.0 + this.random.nextDouble() * 0.25);
                int run = -1;
                byte top = b.topMaterial;
                byte material = b.material;

                for (int y = 127; y >= 0; y--) {
                    int offs = (z * 16 + x) * 128 + y;
                    if (y <= 0 + this.random.nextInt(5)) {
                        blocks[offs] = (byte)Tile.unbreakable.id;
                    } else {
                        byte old = blocks[offs];
                        if (old == 0) {
                            run = -1;
                        } else if (old == Tile.rock.id) {
                            if (run == -1) {
                                if (runDepth <= 0) {
                                    top = 0;
                                    material = (byte)Tile.rock.id;
                                } else if (y >= waterHeight - 4 && y <= waterHeight + 1) {
                                    top = b.topMaterial;
                                    material = b.material;
                                    if (gravel) {
                                        top = 0;
                                    }

                                    if (gravel) {
                                        material = (byte)Tile.gravel.id;
                                    }

                                    if (sand) {
                                        top = (byte)Tile.sand.id;
                                    }

                                    if (sand) {
                                        material = (byte)Tile.sand.id;
                                    }
                                }

                                if (y < waterHeight && top == 0) {
                                    top = (byte)Tile.calmWater.id;
                                }

                                run = runDepth;
                                if (y >= waterHeight - 1) {
                                    blocks[offs] = top;
                                } else {
                                    blocks[offs] = material;
                                }
                            } else if (run > 0) {
                                run--;
                                blocks[offs] = material;
                                if (run == 0 && material == Tile.sand.id) {
                                    run = this.random.nextInt(4);
                                    material = (byte)Tile.sandStone.id;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    public LevelChunk create(int x, int z) {
        return this.getChunk(x, z);
    }

    public LevelChunk getChunk(int xOffs, int zOffs) {
        this.random.setSeed(xOffs * 341873128712L + zOffs * 132897987541L);
        byte[] blocks = new byte[32768];
        LevelChunk levelChunk = new LevelChunk(this.level, blocks, xOffs, zOffs);
        this.biomes = this.level.getBiomeSource().getBiomeBlock(this.biomes, xOffs * 16, zOffs * 16, 16, 16);
        double[] temperatures = this.level.getBiomeSource().temperatures;
        this.prepareHeights(xOffs, zOffs, blocks, this.biomes, temperatures);
        this.buildSurfaces(xOffs, zOffs, blocks, this.biomes);
        this.caveFeature.apply(this, this.level, xOffs, zOffs, blocks);
        levelChunk.recalcHeightmap();
        return levelChunk;
    }

    private double[] getHeights(double[] buffer, int x, int y, int z, int xSize, int ySize, int zSize) {
        if (buffer == null) {
            buffer = new double[xSize * ySize * zSize];
        }

        double s = 684.412;
        double hs = 684.412;
        double[] temperatures = this.level.getBiomeSource().temperatures;
        double[] downfalls = this.level.getBiomeSource().downfalls;
        this.sr = this.scaleNoise.getRegion(this.sr, x, z, xSize, zSize, 1.121, 1.121, 0.5);
        this.dr = this.depthNoise.getRegion(this.dr, x, z, xSize, zSize, 200.0, 200.0, 0.5);
        this.pnr = this.perlinNoise1.getRegion(this.pnr, x, y, z, xSize, ySize, zSize, s / 80.0, hs / 160.0, s / 80.0);
        this.ar = this.lperlinNoise1.getRegion(this.ar, x, y, z, xSize, ySize, zSize, s, hs, s);
        this.br = this.lperlinNoise2.getRegion(this.br, x, y, z, xSize, ySize, zSize, s, hs, s);
        int p = 0;
        int pp = 0;
        int wScale = 16 / xSize;

        for (int xx = 0; xx < xSize; xx++) {
            int xp = xx * wScale + wScale / 2;

            for (int zz = 0; zz < zSize; zz++) {
                int zp = zz * wScale + wScale / 2;
                double temperature = temperatures[xp * 16 + zp];
                double downfall = downfalls[xp * 16 + zp] * temperature;
                double dd = 1.0 - downfall;
                dd *= dd;
                dd *= dd;
                dd = 1.0 - dd;
                double scale = (this.sr[pp] + 256.0) / 512.0;
                scale *= dd;
                if (scale > 1.0) {
                    scale = 1.0;
                }

                double depth = this.dr[pp] / 8000.0;
                if (depth < 0.0) {
                    depth = -depth * 0.3;
                }

                depth = depth * 3.0 - 2.0;
                if (depth < 0.0) {
                    depth /= 2.0;
                    if (depth < -1.0) {
                        depth = -1.0;
                    }

                    depth /= 1.4;
                    depth /= 2.0;
                    scale = 0.0;
                } else {
                    if (depth > 1.0) {
                        depth = 1.0;
                    }

                    depth /= 8.0;
                }

                if (scale < 0.0) {
                    scale = 0.0;
                }

                scale += 0.5;
                depth = depth * ySize / 16.0;
                double yCenter = ySize / 2.0 + depth * 4.0;
                pp++;

                for (int yy = 0; yy < ySize; yy++) {
                    double val = 0.0;
                    double yOffs = (yy - yCenter) * 12.0 / scale;
                    if (yOffs < 0.0) {
                        yOffs *= 4.0;
                    }

                    double bb = this.ar[p] / 512.0;
                    double cc = this.br[p] / 512.0;
                    double v = (this.pnr[p] / 10.0 + 1.0) / 2.0;
                    if (v < 0.0) {
                        val = bb;
                    } else if (v > 1.0) {
                        val = cc;
                    } else {
                        val = bb + (cc - bb) * v;
                    }

                    val -= yOffs;
                    if (yy > ySize - 4) {
                        double slide = (yy - (ySize - 4)) / 3.0F;
                        val = val * (1.0 - slide) + -10.0 * slide;
                    }

                    buffer[p] = val;
                    p++;
                }
            }
        }

        return buffer;
    }

    public boolean hasChunk(int x, int y) {
        return true;
    }

    public void postProcess(ChunkSource parent, int xt, int zt) {
        SandTile.instaFall = true;
        int xo = xt * 16;
        int zo = zt * 16;
        Biome biome = this.level.getBiomeSource().getBiome(xo + 16, zo + 16);
        this.random.setSeed(this.level.getSeed());
        long xScale = this.random.nextLong() / 2L * 2L + 1L;
        long zScale = this.random.nextLong() / 2L * 2L + 1L;
        this.random.setSeed(xt * xScale + zt * zScale ^ this.level.getSeed());
        this.konsentSites.decorate(xo + 8, zo + 8, xo + 23, zo + 23);
        double ss = 0.25;
        if (this.random.nextInt(4) == 0) {
            int x = xo + this.random.nextInt(16) + 8;
            int y = this.random.nextInt(128);
            int z = zo + this.random.nextInt(16) + 8;
            if (!this.konsentSites.touches(x - 8, z - 8, x + 8, z + 8)) {
                new LakeFeature(Tile.calmWater.id).place(this.level, this.random, x, y, z);
            }
        }

        if (this.random.nextInt(8) == 0) {
            int x = xo + this.random.nextInt(16) + 8;
            int y = this.random.nextInt(this.random.nextInt(120) + 8);
            int z = zo + this.random.nextInt(16) + 8;
            if ((y < 64 || this.random.nextInt(10) == 0) && !this.konsentSites.touches(x - 8, z - 8, x + 8, z + 8)) {
                new LakeFeature(Tile.calmLava.id).place(this.level, this.random, x, y, z);
            }
        }

        for (int i = 0; i < 8; i++) {
            int x = xo + this.random.nextInt(16) + 8;
            int y = this.random.nextInt(128);
            int z = zo + this.random.nextInt(16) + 8;
            new MonsterRoomFeature().place(this.level, this.random, x, y, z);
        }

        for (int i = 0; i < 10; i++) {
            int x = xo + this.random.nextInt(16);
            int y = this.random.nextInt(128);
            int z = zo + this.random.nextInt(16);
            new ClayFeature(32).place(this.level, this.random, x, y, z);
        }

        for (int i = 0; i < 20; i++) {
            int x = xo + this.random.nextInt(16);
            int y = this.random.nextInt(128);
            int z = zo + this.random.nextInt(16);
            new OreFeature(Tile.dirt.id, 32).place(this.level, this.random, x, y, z);
        }

        for (int i = 0; i < 10; i++) {
            int x = xo + this.random.nextInt(16);
            int y = this.random.nextInt(128);
            int z = zo + this.random.nextInt(16);
            new OreFeature(Tile.gravel.id, 32).place(this.level, this.random, x, y, z);
        }

        for (int i = 0; i < 20; i++) {
            int x = xo + this.random.nextInt(16);
            int y = this.random.nextInt(128);
            int z = zo + this.random.nextInt(16);
            new OreFeature(Tile.coalOre.id, 16).place(this.level, this.random, x, y, z);
        }

        for (int i = 0; i < 20; i++) {
            int x = xo + this.random.nextInt(16);
            int y = this.random.nextInt(64);
            int z = zo + this.random.nextInt(16);
            new OreFeature(Tile.ironOre.id, 8).place(this.level, this.random, x, y, z);
        }

        for (int i = 0; i < 2; i++) {
            int x = xo + this.random.nextInt(16);
            int y = this.random.nextInt(32);
            int z = zo + this.random.nextInt(16);
            new OreFeature(Tile.goldOre.id, 8).place(this.level, this.random, x, y, z);
        }

        for (int i = 0; i < 8; i++) {
            int x = xo + this.random.nextInt(16);
            int y = this.random.nextInt(16);
            int z = zo + this.random.nextInt(16);
            new OreFeature(Tile.redStoneOre.id, 7).place(this.level, this.random, x, y, z);
        }

        for (int i = 0; i < 1; i++) {
            int x = xo + this.random.nextInt(16);
            int y = this.random.nextInt(16);
            int z = zo + this.random.nextInt(16);
            new OreFeature(Tile.emeraldOre.id, 7).place(this.level, this.random, x, y, z);
        }

        for (int i = 0; i < 1; i++) {
            int x = xo + this.random.nextInt(16);
            int y = this.random.nextInt(16) + this.random.nextInt(16);
            int z = zo + this.random.nextInt(16);
            new OreFeature(Tile.lapisOre.id, 6).place(this.level, this.random, x, y, z);
        }

        ss = 0.5;
        int oFor = (int)((this.forestNoise.getValue(xo * ss, zo * ss) / 8.0 + this.random.nextDouble() * 4.0 + 4.0) / 3.0);
        int forests = 0;
        if (this.random.nextInt(10) == 0) {
            forests++;
        }

        if (biome == Biome.forest) {
            forests += oFor + 5;
        }

        if (biome == Biome.rainForest) {
            forests += oFor + 5;
        }

        if (biome == Biome.seasonalForest) {
            forests += oFor + 2;
        }

        if (biome == Biome.taiga) {
            forests += oFor + 5;
        }

        if (biome == Biome.desert) {
            forests -= 20;
        }

        if (biome == Biome.tundra) {
            forests -= 20;
        }

        if (biome == Biome.plains) {
            forests -= 20;
        }

        for (int i = 0; i < forests; i++) {
            int x = xo + this.random.nextInt(16) + 8;
            int z = zo + this.random.nextInt(16) + 8;
            Feature tree = biome.getTreeFeature(this.random);
            tree.init(1.0, 1.0, 1.0);
            if (!this.konsentSites.touches(x - 6, z - 6, x + 6, z + 6)) {
                tree.place(this.level, this.random, x, this.level.getHeightmap(x, z), z);
            }
        }

        byte count = 0;
        if (biome == Biome.forest) {
            count = 2;
        }

        if (biome == Biome.seasonalForest) {
            count = 4;
        }

        if (biome == Biome.taiga) {
            count = 2;
        }

        if (biome == Biome.plains) {
            count = 3;
        }

        for (int i = 0; i < count; i++) {
            int x = xo + this.random.nextInt(16) + 8;
            int y = this.random.nextInt(128);
            int z = zo + this.random.nextInt(16) + 8;
            new FlowerFeature(Tile.flower.id).place(this.level, this.random, x, y, z);
        }

        byte grassCount = 0;
        if (biome == Biome.forest) {
            grassCount = 2;
        }

        if (biome == Biome.rainForest) {
            grassCount = 10;
        }

        if (biome == Biome.seasonalForest) {
            grassCount = 2;
        }

        if (biome == Biome.taiga) {
            grassCount = 1;
        }

        if (biome == Biome.plains) {
            grassCount = 10;
        }

        for (int i = 0; i < grassCount; i++) {
            byte type = 1;
            if (biome == Biome.rainForest && this.random.nextInt(3) != 0) {
                type = 2;
            }

            int x = xo + this.random.nextInt(16) + 8;
            int y = this.random.nextInt(128);
            int z = zo + this.random.nextInt(16) + 8;
            new TallgrassFeature(Tile.tallgrass.id, type).place(this.level, this.random, x, y, z);
        }

        grassCount = 0;
        if (biome == Biome.desert) {
            grassCount = 2;
        }

        for (int i = 0; i < grassCount; i++) {
            int x = xo + this.random.nextInt(16) + 8;
            int y = this.random.nextInt(128);
            int z = zo + this.random.nextInt(16) + 8;
            new DeadBushFeature(Tile.deadBush.id).place(this.level, this.random, x, y, z);
        }

        if (this.random.nextInt(2) == 0) {
            int x = xo + this.random.nextInt(16) + 8;
            int y = this.random.nextInt(128);
            int z = zo + this.random.nextInt(16) + 8;
            new FlowerFeature(Tile.rose.id).place(this.level, this.random, x, y, z);
        }

        if (this.random.nextInt(4) == 0) {
            int x = xo + this.random.nextInt(16) + 8;
            int y = this.random.nextInt(128);
            int z = zo + this.random.nextInt(16) + 8;
            new FlowerFeature(Tile.mushroom1.id).place(this.level, this.random, x, y, z);
        }

        if (this.random.nextInt(8) == 0) {
            int x = xo + this.random.nextInt(16) + 8;
            int y = this.random.nextInt(128);
            int z = zo + this.random.nextInt(16) + 8;
            new FlowerFeature(Tile.mushroom2.id).place(this.level, this.random, x, y, z);
        }

        for (int i = 0; i < 10; i++) {
            int x = xo + this.random.nextInt(16) + 8;
            int y = this.random.nextInt(128);
            int z = zo + this.random.nextInt(16) + 8;
            new ReedsFeature().place(this.level, this.random, x, y, z);
        }

        if (this.random.nextInt(32) == 0) {
            int x = xo + this.random.nextInt(16) + 8;
            int y = this.random.nextInt(128);
            int z = zo + this.random.nextInt(16) + 8;
            new PumpkinFeature().place(this.level, this.random, x, y, z);
        }

        int cacti = 0;
        if (biome == Biome.desert) {
            cacti += 10;
        }

        for (int i = 0; i < cacti; i++) {
            int x = xo + this.random.nextInt(16) + 8;
            int y = this.random.nextInt(128);
            int z = zo + this.random.nextInt(16) + 8;
            new CactusFeature().place(this.level, this.random, x, y, z);
        }

        for (int i = 0; i < 50; i++) {
            int x = xo + this.random.nextInt(16) + 8;
            int y = this.random.nextInt(this.random.nextInt(120) + 8);
            int z = zo + this.random.nextInt(16) + 8;
            new SpringFeature(Tile.water.id).place(this.level, this.random, x, y, z);
        }

        for (int i = 0; i < 20; i++) {
            int x = xo + this.random.nextInt(16) + 8;
            int y = this.random.nextInt(this.random.nextInt(this.random.nextInt(112) + 8) + 8);
            int z = zo + this.random.nextInt(16) + 8;
            new SpringFeature(Tile.lava.id).place(this.level, this.random, x, y, z);
        }

        this.temperatures = this.level.getBiomeSource().getTemperatureBlock(this.temperatures, xo + 8, zo + 8, 16, 16);

        for (int x = xo + 8; x < xo + 8 + 16; x++) {
            for (int z = zo + 8; z < zo + 8 + 16; z++) {
                int xp = x - (xo + 8);
                int zp = z - (zo + 8);
                int y = this.level.getTopSolidBlock(x, z);
                double temp = this.temperatures[xp * 16 + zp] - (y - 64) / 64.0 * 0.3;
                if (temp < 0.5
                    && y > 0
                    && y < 128
                    && this.level.isEmptyTile(x, y, z)
                    && this.level.getMaterial(x, y - 1, z).blocksMotion()
                    && this.level.getMaterial(x, y - 1, z) != Material.ice) {
                    this.level.setTile(x, y, z, Tile.topSnow.id);
                }
            }
        }

        SandTile.instaFall = false;
    }

    public boolean save(boolean force, ProgressListener progressListener) {
        return true;
    }

    public boolean tick() {
        return false;
    }

    public boolean shouldSave() {
        return true;
    }

    public String gatherStats() {
        return "RandomLevelSource";
    }
}
