package net.minecraft.client.renderer.terrain;

import java.util.Iterator;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import net.minecraft.world.level.FoliageColor;
import net.minecraft.world.level.GrassColor;
import net.minecraft.world.level.biome.BiomeSource;

/**
 * The temperature and downfall of every column of a level, a chunk's worth at a time, kept once worked out: the colour
 * of grass, tall grass and leaves comes from them. A level's biome never changes, so what is kept is never stale, and
 * since it is never changed once kept, any thread may read it. A chunk not yet kept is worked out by whichever thread
 * first asks, with a biome source of that thread's own (see {@link BiomeSource#copy()}): the level's own keeps its
 * results in arrays of its own and is the game thread's.
 *
 * <p>Working out one column at a time, as the blocks used to (three layers of noise for every block of grass), was the
 * dearest part of building a chunk. Each value here is exactly what the level's biome source gives for its column on
 * its own: the noise at a point does not depend on the area asked for.
 */
public final class BiomeCache {
    /** How many chunks may be kept before those far from the camera are let go. */
    private static final int KEEP = 4096;

    private final BiomeSource source;
    private final ThreadLocal<BiomeSource> copies;
    private final ConcurrentHashMap<Long, Column> columns = new ConcurrentHashMap<>();

    /** The temperature and downfall of the 256 columns of one chunk, by (x & 15) << 4 | (z & 15). */
    static final class Column {
        final int chunkX;
        final int chunkZ;
        final double[] temperature = new double[256];
        final double[] downfall = new double[256];

        Column(int chunkX, int chunkZ) {
            this.chunkX = chunkX;
            this.chunkZ = chunkZ;
        }
    }

    public BiomeCache(BiomeSource source) {
        this.source = source;
        this.copies = new ThreadLocal<BiomeSource>() {
            protected BiomeSource initialValue() {
                return BiomeCache.this.source.copy();
            }
        };
    }

    /** A biome source of the calling thread's own, answering as the level's does. */
    public BiomeSource threadSource() {
        return this.copies.get();
    }

    /** The chunk of columns at chunk x, z, worked out now if it is not kept yet. */
    Column column(int chunkX, int chunkZ) {
        Long key = key(chunkX, chunkZ);
        Column column = this.columns.get(key);
        if (column != null) {
            return column;
        }

        column = new Column(chunkX, chunkZ);
        BiomeSource s = this.threadSource();
        s.getBiomeBlock(chunkX << 4, chunkZ << 4, 16, 16);
        // The biome source's arrays run along x first, then z: [dx * 16 + dz].
        for (int dx = 0; dx < 16; dx++) {
            for (int dz = 0; dz < 16; dz++) {
                column.temperature[dx << 4 | dz] = s.temperatures[dx * 16 + dz];
                column.downfall[dx << 4 | dz] = s.downfalls[dx * 16 + dz];
            }
        }

        Column raced = this.columns.putIfAbsent(key, column);
        return raced != null ? raced : column;
    }

    public double temperature(int x, int z) {
        return this.column(x >> 4, z >> 4).temperature[(x & 15) << 4 | (z & 15)];
    }

    public double downfall(int x, int z) {
        return this.column(x >> 4, z >> 4).downfall[(x & 15) << 4 | (z & 15)];
    }

    public int grassColor(int x, int z) {
        Column c = this.column(x >> 4, z >> 4);
        int i = (x & 15) << 4 | (z & 15);
        return GrassColor.get(c.temperature[i], c.downfall[i]);
    }

    public int foliageColor(int x, int z) {
        Column c = this.column(x >> 4, z >> 4);
        int i = (x & 15) << 4 | (z & 15);
        return FoliageColor.get(c.temperature[i], c.downfall[i]);
    }

    /** Lets go of the chunks furthest from chunk x, z while more than {@link #KEEP} are kept. */
    public void trim(int chunkX, int chunkZ) {
        if (this.columns.size() <= KEEP) {
            return;
        }

        int radius = 64;
        while (this.columns.size() > KEEP / 2 && radius >= 8) {
            Iterator<Map.Entry<Long, Column>> it = this.columns.entrySet().iterator();
            while (it.hasNext()) {
                Column c = it.next().getValue();
                if (Math.abs(c.chunkX - chunkX) > radius || Math.abs(c.chunkZ - chunkZ) > radius) {
                    it.remove();
                }
            }

            radius /= 2;
        }
    }

    public int size() {
        return this.columns.size();
    }

    /**
     * The key of chunk x, z: the two packed into a long, then mixed (SplitMix64's finaliser, which loses nothing, so the
     * keys stay apart) so that Long's hash of it, its two halves exclusive-or'ed, spreads nearby chunks over the map's
     * bins. Packed plainly, the hash is chunkX ^ chunkZ, one value for whole diagonals of nearby chunks: the bins fill up
     * and turn into trees, and on Java 8 each look-up in a tree of Longs asks the class for its interfaces under a lock
     * that the builder threads then queue on.
     */
    private static Long key(int chunkX, int chunkZ) {
        long v = (long)chunkX << 32 | chunkZ & 0xFFFFFFFFL;
        v = (v ^ v >>> 30) * 0xBF58476D1CE4E5B9L;
        v = (v ^ v >>> 27) * 0x94D049BB133111EBL;
        return v ^ v >>> 31;
    }

    /**
     * For tests: the most keys of the chunks within radius of x, z that fall in one bin of a hash table as big as a
     * ConcurrentHashMap makes for them. Eight make a bin a tree.
     */
    public static int worstBin(int x, int z, int radius) {
        int n = (2 * radius + 1) * (2 * radius + 1);
        int size = Integer.highestOneBit(Math.max(1, (int)(n / 0.75F)) * 2 - 1);
        int[] bins = new int[size];
        int worst = 0;
        for (int cx = x - radius; cx <= x + radius; cx++) {
            for (int cz = z - radius; cz <= z + radius; cz++) {
                int h = key(cx, cz).hashCode();
                // As ConcurrentHashMap spreads a hash over its bins.
                h = (h ^ h >>> 16) & 0x7FFFFFFF;
                worst = Math.max(worst, ++bins[h & size - 1]);
            }
        }

        return worst;
    }
}
