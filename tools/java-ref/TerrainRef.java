import java.io.*;
import java.lang.reflect.Field;
import java.nio.charset.StandardCharsets;
import java.util.*;
import java.util.concurrent.*;
import java.util.zip.GZIPOutputStream;
import net.minecraft.world.entity.EntityIO;
import net.minecraft.world.entity.MobCategory;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.biome.Biome;
import net.minecraft.world.level.biome.BiomeSource;
import net.minecraft.world.level.dimension.*;
import net.minecraft.world.level.levelgen.*;
import net.minecraft.world.level.levelgen.feature.Feature;
import net.minecraft.world.level.levelgen.synth.*;
import net.minecraft.world.level.storage.MemoryLevelStorage;
import net.minecraft.world.phys.Vec3;

/**
 * Reference values for WP03 (noise, biomes, dimensions, terrain) from the Java PrimeCraft, for the parity tests in
 * crates/world/tests/terrain_parity.rs and crates/worldgen/tests/terrain_parity.rs.
 *
 *   java -cp D:/Downoloads/MinecraftMod/minecraft/bin tools/java-ref/TerrainRef.java data crates/world/tests/data crates/worldgen/tests/data
 *   java -cp D:/Downoloads/MinecraftMod/minecraft/bin tools/java-ref/TerrainRef.java bench [chunks-per-side]
 *
 * "data" writes noise.txt, biomes.txt and dimension.txt into the first directory, and terrain.txt and
 * terrain_full.bin.gz into the second, each through a .new file renamed at the end, so a failed run leaves no
 * truncated reference. "bench" times terrain generation.
 *
 * Doubles and floats are printed as raw bits in hex. Hashes are FNV-1a 64 over bytes; a double hashes as the eight
 * bytes of its raw bits, low byte first. Keep this file ASCII.
 *
 * A Level is made with MemoryLevelStorage and the four-argument constructor, which creates the dimension and its
 * level source but no chunks. The level sources are then made directly and asked for chunks; nothing is added to the
 * level. Their private random is reached by reflection to take the intermediate stages.
 */
public class TerrainRef {
    static final long FNV = 0xcbf29ce484222325L;

    static long fnvByte(long h, int b) {
        h ^= b & 0xff;
        return h * 0x100000001b3L;
    }

    static long fnvLong(long h, long v) {
        for (int i = 0; i < 8; i++) h = fnvByte(h, (int) (v >>> (i * 8)));
        return h;
    }

    static long hashBytes(byte[] b) {
        long h = FNV;
        for (byte x : b) h = fnvByte(h, x);
        return h;
    }

    static long hashDoubles(double[] d, int n) {
        long h = FNV;
        for (int i = 0; i < n; i++) h = fnvLong(h, Double.doubleToRawLongBits(d[i]));
        return h;
    }

    static long hashInts(int[] d) {
        long h = FNV;
        for (int v : d) h = fnvLong(h, v);
        return h;
    }

    static String d(double v) {
        return Long.toHexString(Double.doubleToRawLongBits(v));
    }

    static String f(float v) {
        return Integer.toHexString(Float.floatToRawIntBits(v));
    }

    static String h(long v) {
        return Long.toHexString(v);
    }

    // The seeds: zero, a positive, a negative, a text seed through String.hashCode (as the world screen does), and
    // the seed of b1.7.3's title-screen picture.
    static final long[] SEEDS = {0L, 1234567890123L, -8765432109876543210L, (long) "PrimeCraft".hashCode(), 3257840388504953787L};

    // 32 chunks: near the origin, in all four quadrants, far out, in the far lands, and past where x * 16 overflows.
    static final int[][] CHUNKS = {
        {0, 0}, {1, 0}, {0, 1}, {-1, 0}, {0, -1}, {-1, -1}, {1, 1}, {7, -3},
        {-5, 12}, {15, 15}, {-16, -16}, {31, -32}, {100, -100}, {-123, 45}, {250, 250}, {-500, 1000},
        {1000, -1000}, {-4096, 4096}, {12345, -6789}, {-30000, 30000}, {65536, -65537}, {100000, 100000}, {-200000, 150000}, {500000, -500000},
        {784426, 0}, {-784427, -784427}, {784430, 3}, {1000000, -1000000}, {1874999, 1874999}, {-1875000, -1875000}, {134217733, -134217733}, {-134217735, 2},
    };

    public static void main(String[] args) throws Exception {
        if (args.length >= 3 && args[0].equals("data")) {
            File worldDir = new File(args[1]);
            File dir = new File(args[2]);
            worldDir.mkdirs();
            dir.mkdirs();
            write(worldDir, "noise.txt", noise());
            write(worldDir, "biomes.txt", biomes());
            write(worldDir, "dimension.txt", dimension());
            ByteArrayOutputStream full = new ByteArrayOutputStream();
            write(dir, "terrain.txt", terrain(full));
            File tmp = new File(dir, "terrain_full.bin.gz.new");
            try (OutputStream o = new GZIPOutputStream(new FileOutputStream(tmp))) {
                full.writeTo(o);
            }
            rename(tmp, new File(dir, "terrain_full.bin.gz"));
        } else if (args.length >= 1 && args[0].equals("bench")) {
            bench(args.length > 1 ? Integer.parseInt(args[1]) : 32);
        } else {
            System.err.println("usage: TerrainRef data <world-dir> <worldgen-dir> | bench [chunks-per-side]");
            System.exit(2);
        }
    }

    static void write(File dir, String name, String text) throws IOException {
        File tmp = new File(dir, name + ".new");
        try (Writer w = new OutputStreamWriter(new FileOutputStream(tmp), StandardCharsets.US_ASCII)) {
            w.write(text);
        }
        rename(tmp, new File(dir, name));
    }

    static void rename(File from, File to) throws IOException {
        to.delete();
        if (!from.renameTo(to)) throw new IOException("cannot rename " + from + " to " + to);
    }

    static Level level(Dimension dimension, long seed) {
        return new Level(new MemoryLevelStorage(), "ref", dimension, seed);
    }

    // ---------------------------------------------------------------- noise

    static String noise() {
        StringBuilder out = new StringBuilder();
        long[] seeds = {0L, 42L, -7L, 123456789L, -8765432109876543210L};
        for (long seed : seeds) {
            Random points = new Random(seed ^ 0x5DEECE66DL);

            ImprovedNoise in = new ImprovedNoise(new Random(seed));
            out.append("improved ").append(seed).append(' ').append(d(in.xo)).append(' ').append(d(in.yo)).append(' ').append(d(in.zo)).append('\n');
            for (int i = 0; i < 100; i++) {
                double[] p = point(points, i);
                out.append("improved_noise ").append(seed).append(' ').append(d(p[0])).append(' ').append(d(p[1])).append(' ').append(d(p[2]))
                    .append(' ').append(d(in.noise(p[0], p[1], p[2]))).append(' ').append(d(in.getValue(p[0], p[1]))).append('\n');
            }
            for (int i = 0; i < 12; i++) {
                double[] p = point(points, i);
                double xs = scale(points), ys = scale(points), zs = scale(points), pow = 1.0 / (1 << points.nextInt(8));
                int[][] sizes = {{5, 17, 5}, {16, 1, 16}, {16, 16, 1}, {3, 33, 3}, {1, 1, 1}, {4, 7, 2}};
                int[] s = sizes[i % sizes.length];
                double[] buf = new double[s[0] * s[1] * s[2]];
                Arrays.fill(buf, 0.25 * i);
                in.add(buf, p[0], p[1], p[2], s[0], s[1], s[2], xs, ys, zs, pow);
                out.append("improved_add ").append(seed).append(' ').append(d(p[0])).append(' ').append(d(p[1])).append(' ').append(d(p[2]))
                    .append(' ').append(s[0]).append(' ').append(s[1]).append(' ').append(s[2])
                    .append(' ').append(d(xs)).append(' ').append(d(ys)).append(' ').append(d(zs)).append(' ').append(d(pow))
                    .append(' ').append(d(0.25 * i)).append(' ').append(h(hashDoubles(buf, buf.length))).append(samples(buf)).append('\n');
            }

            for (int levels : new int[] {1, 4, 8, 16}) {
                PerlinNoise pn = new PerlinNoise(new Random(seed), levels);
                for (int i = 0; i < 20; i++) {
                    double[] p = point(points, i);
                    out.append("perlin_value ").append(seed).append(' ').append(levels).append(' ').append(d(p[0])).append(' ').append(d(p[1]))
                        .append(' ').append(d(pn.getValue(p[0], p[1]))).append('\n');
                }
                for (int i = 0; i < 8; i++) {
                    double[] p = point(points, i);
                    double xs = scale(points), ys = scale(points), zs = scale(points);
                    int[][] sizes = {{5, 17, 5}, {16, 1, 16}, {16, 16, 1}, {3, 33, 3}};
                    int[] s = sizes[i % sizes.length];
                    double[] buf = pn.getRegion(null, p[0], p[1], p[2], s[0], s[1], s[2], xs, ys, zs);
                    out.append("perlin_region ").append(seed).append(' ').append(levels).append(' ').append(d(p[0])).append(' ').append(d(p[1])).append(' ').append(d(p[2]))
                        .append(' ').append(s[0]).append(' ').append(s[1]).append(' ').append(s[2])
                        .append(' ').append(d(xs)).append(' ').append(d(ys)).append(' ').append(d(zs))
                        .append(' ').append(h(hashDoubles(buf, buf.length))).append(samples(buf)).append('\n');
                    int x = points.nextInt(2000000) - 1000000, z = points.nextInt(2000000) - 1000000;
                    buf = pn.getRegion(null, x, z, 5, 5, xs, zs, 0.5);
                    out.append("perlin_region2 ").append(seed).append(' ').append(levels).append(' ').append(x).append(' ').append(z)
                        .append(' ').append(d(xs)).append(' ').append(d(zs)).append(' ').append(h(hashDoubles(buf, buf.length))).append(samples(buf)).append('\n');
                }
            }

            SimplexNoise sn = new SimplexNoise(new Random(seed));
            out.append("simplex ").append(seed).append(' ').append(d(sn.xo)).append(' ').append(d(sn.yo)).append(' ').append(d(sn.zo)).append('\n');
            for (int i = 0; i < 12; i++) {
                double[] p = point(points, i);
                double xs = scale(points), ys = scale(points), pow = points.nextDouble();
                int w = 1 + points.nextInt(16), hh = 1 + points.nextInt(16);
                double[] buf = new double[w * hh];
                Arrays.fill(buf, 0.5);
                sn.add(buf, p[0], p[1], w, hh, xs, ys, pow);
                out.append("simplex_add ").append(seed).append(' ').append(d(p[0])).append(' ').append(d(p[1])).append(' ').append(w).append(' ').append(hh)
                    .append(' ').append(d(xs)).append(' ').append(d(ys)).append(' ').append(d(pow)).append(' ').append(d(0.5)).append(' ').append(h(hashDoubles(buf, buf.length))).append(samples(buf)).append('\n');
            }
            // Whole numbers and zero, where fastfloor is off by one.
            double[] buf = new double[9];
            sn.add(buf, -4.0, -4.0, 3, 3, 1.0, 1.0, 1.0);
            out.append("simplex_add ").append(seed).append(' ').append(d(-4.0)).append(' ').append(d(-4.0)).append(" 3 3 ").append(d(1.0)).append(' ').append(d(1.0))
                .append(' ').append(d(1.0)).append(' ').append(d(0.0)).append(' ').append(h(hashDoubles(buf, buf.length))).append(samples(buf)).append('\n');

            for (int levels : new int[] {1, 2, 4}) {
                PerlinSimplexNoise ps = new PerlinSimplexNoise(new Random(seed), levels);
                for (int i = 0; i < 6; i++) {
                    double[] p = point(points, i);
                    double xs = scale(points), zs = scale(points), freq = points.nextDouble(), amp = points.nextDouble();
                    int w = 1 + points.nextInt(16), hh = 1 + points.nextInt(16);
                    double[] b1 = ps.getRegion(null, p[0], p[1], w, hh, xs, zs, freq);
                    double[] b2 = ps.getRegion(null, p[0], p[1], w, hh, xs, zs, freq, amp);
                    out.append("perlin_simplex ").append(seed).append(' ').append(levels).append(' ').append(d(p[0])).append(' ').append(d(p[1])).append(' ').append(w).append(' ').append(hh)
                        .append(' ').append(d(xs)).append(' ').append(d(zs)).append(' ').append(d(freq)).append(' ').append(d(amp))
                        .append(' ').append(h(hashDoubles(b1, b1.length))).append(' ').append(h(hashDoubles(b2, b2.length))).append(samples(b2)).append('\n');
                }
            }
        }
        return out.toString();
    }

    /** A point, mostly in the range the game uses, sometimes far out or huge enough that (int) saturates. */
    static double[] point(Random r, int i) {
        double range = switch (i % 5) {
            case 0 -> 10.0;
            case 1 -> 1000.0;
            case 2 -> 1.0e6;
            case 3 -> 1.0e9;
            default -> 4.0e9;
        };
        return new double[] {(r.nextDouble() * 2 - 1) * range, (r.nextDouble() * 2 - 1) * range, (r.nextDouble() * 2 - 1) * range};
    }

    static double scale(Random r) {
        return r.nextDouble() * (r.nextBoolean() ? 1.0 : 700.0);
    }

    /** Eight values spread over the buffer, as " index:bits". */
    static String samples(double[] b) {
        StringBuilder s = new StringBuilder();
        for (int k = 0; k < 8; k++) {
            int i = (int) ((long) k * (b.length - 1) / 7);
            s.append(' ').append(i).append(':').append(d(b[i]));
        }
        return s.toString();
    }

    // ---------------------------------------------------------------- biomes

    static final Biome[] BIOMES = {
        Biome.rainForest, Biome.swampland, Biome.seasonalForest, Biome.forest, Biome.savanna, Biome.shrubland, Biome.taiga,
        Biome.desert, Biome.plains, Biome.iceDesert, Biome.tundra, Biome.hell, Biome.sky,
    };

    static int biomeIndex(Biome b) {
        for (int i = 0; i < BIOMES.length; i++) if (BIOMES[i] == b) return i;
        throw new IllegalStateException("unknown biome " + b.name);
    }

    @SuppressWarnings("unchecked")
    static String mobs(List<Biome.MobSpawnerData> list) throws Exception {
        Field f = EntityIO.class.getDeclaredField("classIdMap");
        f.setAccessible(true);
        Map<Class<?>, String> ids = (Map<Class<?>, String>) f.get(null);
        StringBuilder s = new StringBuilder();
        for (Biome.MobSpawnerData m : list) s.append(s.length() == 0 ? "" : ",").append(ids.get(m.mobClass)).append('*').append(m.randomWeight);
        return s.length() == 0 ? "-" : s.toString();
    }

    static String biomes() throws Exception {
        StringBuilder out = new StringBuilder();
        Field mapField = Biome.class.getDeclaredField("map");
        mapField.setAccessible(true);
        Biome[] map = (Biome[]) mapField.get(null);
        out.append("biome_map ");
        for (int i = 0; i < 4096; i++) out.append((char) ('a' + biomeIndex(map[i])));
        out.append('\n');

        for (Biome b : BIOMES) {
            out.append("biome ").append(biomeIndex(b)).append(' ').append(b.name.replace(' ', '_')).append(' ').append(b.color).append(' ').append(b.topMaterial)
                .append(' ').append(b.material).append(' ').append(b.leafColor).append(' ').append(b.isSnowCovered()).append(' ').append(b.canRain())
                .append(' ').append(mobs(b.getMobs(MobCategory.monster))).append(' ').append(mobs(b.getMobs(MobCategory.creature)))
                .append(' ').append(mobs(b.getMobs(MobCategory.waterCreature))).append('\n');
            out.append("sky_color ").append(biomeIndex(b));
            for (int i = -40; i <= 40; i++) {
                float t = i * 0.1F;
                out.append(' ').append(f(t)).append(':').append(Integer.toHexString(b.getSkyColor(t)));
            }
            out.append('\n');
            Random r = new Random(biomeIndex(b) * 31L + 5);
            out.append("trees ").append(biomeIndex(b));
            for (int i = 0; i < 40; i++) {
                Feature tree = b.getTreeFeature(r);
                out.append(' ').append(tree.getClass().getSimpleName());
            }
            out.append(" next ").append(r.nextInt()).append('\n');
        }

        for (long seed : SEEDS) {
            Level level = level(new NormalDimension(), seed);
            BiomeSource bs = level.getBiomeSource();
            for (int k = 0; k < CHUNKS.length; k++) {
                int x = CHUNKS[k][0] * 16, z = CHUNKS[k][1] * 16;
                Biome[] biomes = bs.getBiomeBlock(null, x, z, 16, 16);
                int[] ids = new int[256];
                for (int i = 0; i < 256; i++) ids[i] = biomeIndex(biomes[i]);
                out.append("biome_block ").append(seed).append(' ').append(x).append(' ').append(z).append(' ').append(h(hashDoubles(bs.temperatures, 256)))
                    .append(' ').append(h(hashDoubles(bs.downfalls, 256))).append(' ').append(h(hashInts(ids))).append('\n');
                if ((seed == SEEDS[0] || seed == SEEDS[2]) && (k < 2 || k == 24)) {
                    out.append("biome_block_full ").append(seed).append(' ').append(x).append(' ').append(z);
                    for (int i = 0; i < 256; i++) out.append(' ').append(ids[i]).append(':').append(d(bs.temperatures[i])).append(':').append(d(bs.downfalls[i]));
                    out.append('\n');
                }
                double[] temps = bs.getTemperatureBlock(null, x + 8, z + 8, 16, 16);
                out.append("temperature_block ").append(seed).append(' ').append(x + 8).append(' ').append(z + 8).append(' ').append(h(hashDoubles(temps, 256))).append('\n');
                Biome one = bs.getBiome(x + 3, z + 11);
                out.append("biome_one ").append(seed).append(' ').append(x + 3).append(' ').append(z + 11).append(' ').append(biomeIndex(one))
                    .append(' ').append(d(bs.temperatures[0])).append(' ').append(d(bs.downfalls[0])).append(' ').append(d(bs.getTemperature(x + 3, z + 11))).append('\n');
            }
        }
        return out.toString();
    }

    // ---------------------------------------------------------------- dimensions

    static String dimension() {
        StringBuilder out = new StringBuilder();
        Dimension[] dims = {new NormalDimension(), new HellDimension(), new SkyDimension(), new FlatDimension()};
        String[] names = {"normal", "hell", "sky", "flat"};
        for (int k = 0; k < dims.length; k++) {
            Dimension dim = dims[k];
            level(dim, 99L);
            out.append("dim ").append(names[k]).append(' ').append(dim.id).append(' ').append(dim.foggy).append(' ').append(dim.ultraWarm)
                .append(' ').append(dim.hasCeiling).append(' ').append(dim.mayRespawn()).append(' ').append(f(dim.getCloudHeight())).append(' ').append(dim.hasLowerSky());
            for (float v : dim.brightnessRamp) out.append(' ').append(f(v));
            out.append('\n');

            for (float a : new float[] {0.0F, 0.5F, 1.0F}) {
                long hash = FNV;
                StringBuilder some = new StringBuilder();
                for (int t = 0; t < 24000; t++) {
                    float v = dim.getTimeOfDay(t, a);
                    hash = fnvLong(hash, Float.floatToRawIntBits(v));
                    if (t % 997 == 0) some.append(' ').append(t).append(':').append(f(v));
                }
                out.append("time_of_day ").append(names[k]).append(' ').append(f(a)).append(' ').append(h(hash)).append(some).append('\n');
            }
            out.append("time_of_day_odd ").append(names[k]);
            Random r = new Random(k);
            long[] times = {-1L, -24001L, -23999L, 24000L * 1000 + 5, Long.MAX_VALUE, Long.MIN_VALUE, 6000L, 18000L};
            for (long t : times) {
                float a = r.nextFloat();
                out.append(' ').append(t).append(':').append(f(a)).append(':').append(f(dim.getTimeOfDay(t, a)));
            }
            for (int i = 0; i < 200; i++) {
                long t = r.nextLong() % 1000000000L;
                float a = r.nextFloat();
                out.append(' ').append(t).append(':').append(f(a)).append(':').append(f(dim.getTimeOfDay(t, a)));
            }
            out.append('\n');

            long sunHash = FNV, fogHash = FNV;
            for (int i = 0; i <= 2000; i++) {
                float td = i / 2000.0F;
                float[] c = dim.getSunriseColor(td, 0.0F);
                if (c == null) {
                    sunHash = fnvLong(sunHash, -1L);
                } else {
                    for (float v : c) sunHash = fnvLong(sunHash, Float.floatToRawIntBits(v));
                }
                Vec3 fog = dim.getFogColor(td, 0.0F);
                fogHash = fnvLong(fnvLong(fnvLong(fogHash, Double.doubleToRawLongBits(fog.x)), Double.doubleToRawLongBits(fog.y)), Double.doubleToRawLongBits(fog.z));
            }
            out.append("sky_colors ").append(names[k]).append(' ').append(h(sunHash)).append(' ').append(h(fogHash)).append('\n');
        }
        return out.toString();
    }

    // ---------------------------------------------------------------- terrain

    static Random randomOf(Object source) throws Exception {
        Field f = source.getClass().getDeclaredField("random");
        f.setAccessible(true);
        return (Random) f.get(source);
    }

    /** The density grid the source's last prepareHeights computed (its private getHeights buffer). */
    static double[] densityOf(Object source) throws Exception {
        Field f = source.getClass().getDeclaredField("buffer");
        f.setAccessible(true);
        return (double[]) f.get(source);
    }

    static long chunkSeed(int x, int z) {
        return x * 341873128712L + z * 132897987541L;
    }

    static String terrain(ByteArrayOutputStream full) throws Exception {
        StringBuilder out = new StringBuilder();
        DataOutputStream fullOut = new DataOutputStream(full);
        for (long seed : SEEDS) {
            boolean keepFull = seed == SEEDS[0] || seed == SEEDS[2];

            Level normal = level(new NormalDimension(), seed);
            RandomLevelSource rs = new RandomLevelSource(normal, seed);
            Random rsRandom = randomOf(rs);
            for (int[] c : CHUNKS) {
                int x = c[0], z = c[1];
                byte[] stage1 = new byte[32768];
                Biome[] biomes = normal.getBiomeSource().getBiomeBlock(null, x * 16, z * 16, 16, 16);
                rs.prepareHeights(x, z, stage1, biomes, normal.getBiomeSource().temperatures);
                double[] density = densityOf(rs);
                out.append("density normal ").append(seed).append(' ').append(x).append(' ').append(z).append(' ').append(density.length)
                    .append(' ').append(h(hashDoubles(density, density.length))).append(samples(density)).append('\n');
                byte[] stage2 = stage1.clone();
                rsRandom.setSeed(chunkSeed(x, z));
                rs.buildSurfaces(x, z, stage2, biomes);
                byte[] blocks = rs.getChunk(x, z).blocks;
                out.append("chunk normal ").append(seed).append(' ').append(x).append(' ').append(z).append(' ').append(h(hashBytes(stage1)))
                    .append(' ').append(h(hashBytes(stage2))).append(' ').append(h(hashBytes(blocks))).append('\n');
                if (keepFull && (x == 0 && z == 0 || x == -1 && z == -1 || x == 784426)) record(fullOut, 0, seed, x, z, blocks);
            }
            for (int k = 0; k < 6; k++) {
                int xc = CHUNKS[k * 5][0], zc = CHUNKS[k * 5][1];
                int[] heights = new int[256];
                for (int i = 0; i < 256; i++) heights[i] = rs.terrainHeight(xc * 16 + i / 16, zc * 16 + i % 16);
                out.append("terrain_height ").append(seed).append(' ').append(xc).append(' ').append(zc).append(' ').append(h(hashInts(heights)))
                    .append(' ').append(heights[0]).append(' ').append(heights[17]).append(' ').append(heights[255]).append('\n');
            }

            Level hell = level(new HellDimension(), seed);
            HellRandomLevelSource hs = new HellRandomLevelSource(hell, seed);
            Random hsRandom = randomOf(hs);
            for (int[] c : CHUNKS) {
                int x = c[0], z = c[1];
                byte[] stage1 = new byte[32768];
                hs.prepareHeights(x, z, stage1);
                double[] density = densityOf(hs);
                out.append("density hell ").append(seed).append(' ').append(x).append(' ').append(z).append(' ').append(density.length)
                    .append(' ').append(h(hashDoubles(density, density.length))).append(samples(density)).append('\n');
                byte[] stage2 = stage1.clone();
                hsRandom.setSeed(chunkSeed(x, z));
                hs.buildSurfaces(x, z, stage2);
                byte[] blocks = hs.getChunk(x, z).blocks;
                out.append("chunk hell ").append(seed).append(' ').append(x).append(' ').append(z).append(' ').append(h(hashBytes(stage1)))
                    .append(' ').append(h(hashBytes(stage2))).append(' ').append(h(hashBytes(blocks))).append('\n');
                if (keepFull && x == 0 && z == 0) record(fullOut, 1, seed, x, z, blocks);
            }

            Level sky = level(new SkyDimension(), seed);
            SkyLevelSource ss = new SkyLevelSource(sky, seed);
            Random ssRandom = randomOf(ss);
            for (int[] c : CHUNKS) {
                int x = c[0], z = c[1];
                byte[] stage1 = new byte[32768];
                Biome[] biomes = sky.getBiomeSource().getBiomeBlock(null, x * 16, z * 16, 16, 16);
                ss.prepareHeights(x, z, stage1, biomes, sky.getBiomeSource().temperatures);
                double[] density = densityOf(ss);
                out.append("density sky ").append(seed).append(' ').append(x).append(' ').append(z).append(' ').append(density.length)
                    .append(' ').append(h(hashDoubles(density, density.length))).append(samples(density)).append('\n');
                byte[] stage2 = stage1.clone();
                ssRandom.setSeed(chunkSeed(x, z));
                ss.buildSurfaces(x, z, stage2, biomes);
                byte[] blocks = ss.getChunk(x, z).blocks;
                out.append("chunk sky ").append(seed).append(' ').append(x).append(' ').append(z).append(' ').append(h(hashBytes(stage1)))
                    .append(' ').append(h(hashBytes(stage2))).append(' ').append(h(hashBytes(blocks))).append('\n');
                if (keepFull && x == 0 && z == 0) record(fullOut, 2, seed, x, z, blocks);
            }
        }

        String[] layerStrings = {FlatLevelSource.DEFAULT_LAYERS, "7,2*3, 12*24 ,0,5*1,200*2", "1*0,3*49,1*101"};
        for (String layers : layerStrings) {
            Level flat = level(new FlatDimension(layers), 5L);
            FlatLevelSource fs = new FlatLevelSource(flat, layers);
            for (int k = 0; k < 4; k++) {
                int x = CHUNKS[k * 7][0], z = CHUNKS[k * 7][1];
                byte[] blocks = fs.getChunk(x, z).blocks;
                out.append("chunk_flat ").append(layers.replace(' ', '_')).append(' ').append(x).append(' ').append(z).append(' ').append(fs.getSurfaceY())
                    .append(' ').append(h(hashBytes(blocks))).append('\n');
            }
        }

        // The Nether's Math.cos table, cold and after the JIT has compiled the expression.
        out.append("hell_cos");
        for (int i = 0; i < 17; i++) out.append(' ').append(d(Math.cos(i * Math.PI * 6.0 / 17)));
        out.append('\n');
        double sink = 0;
        for (int n = 0; n < 2000000; n++) sink += Math.cos((n % 17) * Math.PI * 6.0 / 17);
        out.append("hell_cos_hot");
        for (int i = 0; i < 17; i++) out.append(' ').append(d(cosHot(i)));
        out.append(sink == 0.123 ? " !" : "").append('\n');
        fullOut.flush();
        return out.toString();
    }

    static double cosHot(int i) {
        double v = 0;
        for (int n = 0; n < 200000; n++) v = Math.cos(i * Math.PI * 6.0 / 17);
        return v;
    }

    static void record(DataOutputStream o, int dim, long seed, int x, int z, byte[] blocks) throws IOException {
        o.writeInt(dim);
        o.writeLong(seed);
        o.writeInt(x);
        o.writeInt(z);
        o.write(blocks);
    }

    // ---------------------------------------------------------------- speed

    /** Terrain alone, as Rust's get_chunk makes it: biomes, heights, surfaces, caves, with no LevelChunk. */
    static byte[] terrainOnly(Level level, RandomLevelSource rs, Random random, LargeFeature caves, int x, int z) {
        random.setSeed(chunkSeed(x, z));
        byte[] blocks = new byte[32768];
        Biome[] biomes = level.getBiomeSource().getBiomeBlock(null, x * 16, z * 16, 16, 16);
        rs.prepareHeights(x, z, blocks, biomes, level.getBiomeSource().temperatures);
        rs.buildSurfaces(x, z, blocks, biomes);
        caves.apply(rs, level, x, z, blocks);
        return blocks;
    }

    static void bench(int side) throws Exception {
        long seed = 1234567890123L;
        int n = side * side;
        System.out.println("java " + System.getProperty("java.version") + ", " + Runtime.getRuntime().availableProcessors() + " cores, " + n + " chunks per run, seed " + seed);
        Level level = level(new NormalDimension(), seed);
        RandomLevelSource rs = new RandomLevelSource(level, seed);
        Random random = randomOf(rs);
        LargeFeature caves = new LargeCaveFeature();
        long sink = 0;
        // Warm up on other chunks, so the JIT has compiled everything.
        for (int i = 0; i < 2000; i++) sink += terrainOnly(level, rs, random, caves, 5000 + i % 50, -5000 - i / 50)[64];
        for (int run = 0; run < 3; run++) {
            long t0 = System.nanoTime();
            for (int i = 0; i < n; i++) sink += terrainOnly(level, rs, random, caves, i % side, i / side)[64];
            long t1 = System.nanoTime();
            for (int i = 0; i < n; i++) sink += rs.getChunk(i % side, i / side).blocks[64];
            long t2 = System.nanoTime();
            System.out.printf("normal, one thread: terrain %.3f ms/chunk (%.0f chunks/s); getChunk with LevelChunk %.3f ms/chunk%n",
                (t1 - t0) / 1e6 / n, n / ((t1 - t0) / 1e9), (t2 - t1) / 1e6 / n);
        }

        Level hellLevel = level(new HellDimension(), seed);
        HellRandomLevelSource hs = new HellRandomLevelSource(hellLevel, seed);
        for (int i = 0; i < 1000; i++) sink += hs.getChunk(5000 + i % 50, -5000 - i / 50).blocks[64];
        long t0 = System.nanoTime();
        for (int i = 0; i < n; i++) sink += hs.getChunk(i % side, i / side).blocks[64];
        long t1 = System.nanoTime();
        System.out.printf("hell, one thread: getChunk %.3f ms/chunk (%.0f chunks/s)%n", (t1 - t0) / 1e6 / n, n / ((t1 - t0) / 1e9));

        // Every core, each thread with its own level and source, as RESEARCH.md says a Java worker would need.
        int threads = Runtime.getRuntime().availableProcessors();
        ExecutorService pool = Executors.newFixedThreadPool(threads);
        List<Callable<Long>> jobs = new ArrayList<>();
        for (int t = 0; t < threads; t++) {
            final int id = t;
            jobs.add(() -> {
                Level l = level(new NormalDimension(), seed);
                RandomLevelSource s = new RandomLevelSource(l, seed);
                Random r = randomOf(s);
                LargeFeature c = new LargeCaveFeature();
                long k = 0;
                for (int i = 0; i < 400; i++) k += terrainOnly(l, s, r, c, 9000 + id * 100 + i % 20, i / 20)[64];
                return k;
            });
        }
        for (Future<Long> fu : pool.invokeAll(jobs)) sink += fu.get();
        for (int run = 0; run < 3; run++) {
            final List<Callable<Long>> work = new ArrayList<>();
            final int per = (n + threads - 1) / threads;
            for (int t = 0; t < threads; t++) {
                final int id = t;
                work.add(() -> {
                    Level l = level(new NormalDimension(), seed);
                    RandomLevelSource s = new RandomLevelSource(l, seed);
                    Random r = randomOf(s);
                    LargeFeature c = new LargeCaveFeature();
                    long k = 0;
                    for (int i = id * per; i < Math.min(n, (id + 1) * per); i++) k += terrainOnly(l, s, r, c, i % side, i / side)[64];
                    return k;
                });
            }
            long a = System.nanoTime();
            for (Future<Long> fu : pool.invokeAll(work)) sink += fu.get();
            long b = System.nanoTime();
            System.out.printf("normal, %d threads (one level and source each, made inside the timing): terrain %.0f chunks/s%n", threads, n / ((b - a) / 1e9));
        }
        pool.shutdown();
        System.out.println("(sink " + sink + ")");
    }
}
