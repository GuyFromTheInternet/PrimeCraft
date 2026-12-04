package net.minecraft.world.level.levelgen;

import java.util.Random;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.chunk.ChunkSource;
import net.minecraft.world.level.chunk.LevelChunk;
import net.minecraft.world.level.levelgen.feature.FlowerFeature;
import net.minecraft.world.level.levelgen.feature.HellFireFeature;
import net.minecraft.world.level.levelgen.feature.HellPortalFeature;
import net.minecraft.world.level.levelgen.feature.HellSpringFeature;
import net.minecraft.world.level.levelgen.feature.LightGemFeature;
import net.minecraft.world.level.levelgen.synth.PerlinNoise;
import net.minecraft.world.level.tile.SandTile;
import net.minecraft.world.level.tile.Tile;
import util.ProgressListener;

public class HellRandomLevelSource implements ChunkSource {
    private Random random;
    private PerlinNoise lperlinNoise1;
    private PerlinNoise lperlinNoise2;
    private PerlinNoise perlinNoise1;
    private PerlinNoise perlinNoise2;
    private PerlinNoise perlinNoise3;
    public PerlinNoise scaleNoise;
    public PerlinNoise depthNoise;
    private Level level;
    private double[] buffer;
    private double[] sandBuffer = new double[256];
    private double[] gravelBuffer = new double[256];
    private double[] depthBuffer = new double[256];
    private LargeFeature caveFeature = new LargeHellCaveFeature();
    double[] pnr;
    double[] ar;
    double[] br;
    double[] sr;
    double[] dr;

    public HellRandomLevelSource(Level level, long seed) {
        this.level = level;
        this.random = new Random(seed);
        this.lperlinNoise1 = new PerlinNoise(this.random, 16);
        this.lperlinNoise2 = new PerlinNoise(this.random, 16);
        this.perlinNoise1 = new PerlinNoise(this.random, 8);
        this.perlinNoise2 = new PerlinNoise(this.random, 4);
        this.perlinNoise3 = new PerlinNoise(this.random, 4);
        this.scaleNoise = new PerlinNoise(this.random, 10);
        this.depthNoise = new PerlinNoise(this.random, 16);
    }

    public void prepareHeights(int xOffs, int zOffs, byte[] blocks) {
        byte xChunks = 4;
        byte waterHeight = 32;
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
                                int tileId = 0;
                                if (yc * 8 + y < waterHeight) {
                                    tileId = Tile.calmLava.id;
                                }

                                if (val > 0.0) {
                                    tileId = Tile.hellRock.id;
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

    public void buildSurfaces(int xOffs, int zOffs, byte[] blocks) {
        byte waterHeight = 64;
        double s = 0.03125;
        this.sandBuffer = this.perlinNoise2.getRegion(this.sandBuffer, xOffs * 16, zOffs * 16, 0.0, 16, 16, 1, s, s, 1.0);
        this.gravelBuffer = this.perlinNoise2.getRegion(this.gravelBuffer, xOffs * 16, 109.0134, zOffs * 16, 16, 1, 16, s, 1.0, s);
        this.depthBuffer = this.perlinNoise3.getRegion(this.depthBuffer, xOffs * 16, zOffs * 16, 0.0, 16, 16, 1, s * 2.0, s * 2.0, s * 2.0);

        for (int x = 0; x < 16; x++) {
            for (int z = 0; z < 16; z++) {
                boolean sand = this.sandBuffer[x + z * 16] + this.random.nextDouble() * 0.2 > 0.0;
                boolean gravel = this.gravelBuffer[x + z * 16] + this.random.nextDouble() * 0.2 > 0.0;
                int runDepth = (int)(this.depthBuffer[x + z * 16] / 3.0 + 3.0 + this.random.nextDouble() * 0.25);
                int run = -1;
                byte top = (byte)Tile.hellRock.id;
                byte material = (byte)Tile.hellRock.id;

                for (int y = 127; y >= 0; y--) {
                    int offs = (z * 16 + x) * 128 + y;
                    if (y >= 127 - this.random.nextInt(5)) {
                        blocks[offs] = (byte)Tile.unbreakable.id;
                    } else if (y <= 0 + this.random.nextInt(5)) {
                        blocks[offs] = (byte)Tile.unbreakable.id;
                    } else {
                        byte old = blocks[offs];
                        if (old == 0) {
                            run = -1;
                        } else if (old == Tile.hellRock.id) {
                            if (run == -1) {
                                if (runDepth <= 0) {
                                    top = 0;
                                    material = (byte)Tile.hellRock.id;
                                } else if (y >= waterHeight - 4 && y <= waterHeight + 1) {
                                    top = (byte)Tile.hellRock.id;
                                    material = (byte)Tile.hellRock.id;
                                    if (gravel) {
                                        top = (byte)Tile.gravel.id;
                                    }

                                    if (gravel) {
                                        material = (byte)Tile.hellRock.id;
                                    }

                                    if (sand) {
                                        top = (byte)Tile.hellSand.id;
                                    }

                                    if (sand) {
                                        material = (byte)Tile.hellSand.id;
                                    }
                                }

                                if (y < waterHeight && top == 0) {
                                    top = (byte)Tile.calmLava.id;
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

    public LevelChunk getChunk(int x, int z) {
        this.random.setSeed(x * 341873128712L + z * 132897987541L);
        byte[] blocks = new byte[32768];
        this.prepareHeights(x, z, blocks);
        this.buildSurfaces(x, z, blocks);
        this.caveFeature.apply(this, this.level, x, z, blocks);
        return new LevelChunk(this.level, blocks, x, z);
    }

    private double[] getHeights(double[] buffer, int x, int y, int z, int xSize, int ySize, int zSize) {
        if (buffer == null) {
            buffer = new double[xSize * ySize * zSize];
        }

        double s = 684.412;
        double hs = 2053.236;
        this.sr = this.scaleNoise.getRegion(this.sr, x, y, z, xSize, 1, zSize, 1.0, 0.0, 1.0);
        this.dr = this.depthNoise.getRegion(this.dr, x, y, z, xSize, 1, zSize, 100.0, 0.0, 100.0);
        this.pnr = this.perlinNoise1.getRegion(this.pnr, x, y, z, xSize, ySize, zSize, s / 80.0, hs / 60.0, s / 80.0);
        this.ar = this.lperlinNoise1.getRegion(this.ar, x, y, z, xSize, ySize, zSize, s, hs, s);
        this.br = this.lperlinNoise2.getRegion(this.br, x, y, z, xSize, ySize, zSize, s, hs, s);
        int p = 0;
        int pp = 0;
        double[] yoffs = new double[ySize];

        for (int xx = 0; xx < ySize; xx++) {
            yoffs[xx] = Math.cos(xx * Math.PI * 6.0 / ySize) * 2.0;
            double dd = xx;
            if (xx > ySize / 2) {
                dd = ySize - 1 - xx;
            }

            if (dd < 4.0) {
                dd = 4.0 - dd;
                yoffs[xx] -= dd * dd * dd * 10.0;
            }
        }

        for (int zz = 0; zz < xSize; zz++) {
            for (int i = 0; i < zSize; i++) {
                double scale = (this.sr[pp] + 256.0) / 512.0;
                if (scale > 1.0) {
                    scale = 1.0;
                }

                double target = 0.0;
                double depth = this.dr[pp] / 8000.0;
                if (depth < 0.0) {
                    depth = -depth;
                }

                depth = depth * 3.0 - 3.0;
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

                    depth /= 6.0;
                }

                scale += 0.5;
                depth = depth * ySize / 16.0;
                pp++;

                for (int yy = 0; yy < ySize; yy++) {
                    double val = 0.0;
                    double yOffs = yoffs[yy];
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

                    if (yy < target) {
                        double slide = (target - yy) / 4.0;
                        if (slide < 0.0) {
                            slide = 0.0;
                        }

                        if (slide > 1.0) {
                            slide = 1.0;
                        }

                        val = val * (1.0 - slide) + -10.0 * slide;
                    }

                    buffer[p] = val;
                    p++;
                }
            }
        }

        return buffer;
    }

    public boolean hasChunk(int x, int z) {
        return true;
    }

    public void postProcess(ChunkSource parent, int x, int z) {
        SandTile.instaFall = true;
        int xo = x * 16;
        int zo = z * 16;

        for (int i = 0; i < 8; i++) {
            int xx = xo + this.random.nextInt(16) + 8;
            int y = this.random.nextInt(120) + 4;
            int zz = zo + this.random.nextInt(16) + 8;
            new HellSpringFeature(Tile.lava.id).place(this.level, this.random, xx, y, zz);
        }

        int count = this.random.nextInt(this.random.nextInt(10) + 1) + 1;

        for (int i = 0; i < count; i++) {
            int xx = xo + this.random.nextInt(16) + 8;
            int y = this.random.nextInt(120) + 4;
            int zz = zo + this.random.nextInt(16) + 8;
            new HellFireFeature().place(this.level, this.random, xx, y, zz);
        }

        count = this.random.nextInt(this.random.nextInt(10) + 1);

        for (int i = 0; i < count; i++) {
            int xx = xo + this.random.nextInt(16) + 8;
            int yy = this.random.nextInt(120) + 4;
            int zz = zo + this.random.nextInt(16) + 8;
            new LightGemFeature().place(this.level, this.random, xx, yy, zz);
        }

        for (int i = 0; i < 10; i++) {
            int xx = xo + this.random.nextInt(16) + 8;
            int yy = this.random.nextInt(128);
            int zz = zo + this.random.nextInt(16) + 8;
            new HellPortalFeature().place(this.level, this.random, xx, yy, zz);
        }

        if (this.random.nextInt(1) == 0) {
            int xx = xo + this.random.nextInt(16) + 8;
            int y = this.random.nextInt(128);
            int zz = zo + this.random.nextInt(16) + 8;
            new FlowerFeature(Tile.mushroom1.id).place(this.level, this.random, xx, y, zz);
        }

        if (this.random.nextInt(1) == 0) {
            int xx = xo + this.random.nextInt(16) + 8;
            int y = this.random.nextInt(128);
            int zz = zo + this.random.nextInt(16) + 8;
            new FlowerFeature(Tile.mushroom2.id).place(this.level, this.random, xx, y, zz);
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
        return "HellRandomLevelSource";
    }
}
