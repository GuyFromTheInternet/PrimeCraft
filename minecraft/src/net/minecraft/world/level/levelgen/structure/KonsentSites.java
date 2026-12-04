package net.minecraft.world.level.levelgen.structure;

import java.util.Arrays;
import java.util.HashMap;
import java.util.Map;
import java.util.Random;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.levelgen.RandomLevelSource;

/**
 * Where {@link KonsentBuilding}s stand in a world. The world is cut into square regions; each may hold one site, at a
 * place, turn and height fixed by the seed alone, and only where the bare terrain is dry, low and nearly flat. Every
 * chunk that decorates part of a site draws that part, so a site is finished once all its chunks are decorated.
 */
public final class KonsentSites {
    /** The side of a region, in blocks. */
    public static final int REGION = 512;
    /** How far a site keeps from its region's edges; more than anything that avoids a site reaches. */
    private static final int EDGE = 48;
    /** Ground heights tried before a site is accepted, as local {u, w}: corners, edges and centre of the site and building. */
    private static final int[][] PROBES = {
        {KonsentBuilding.SITE_U0, KonsentBuilding.SITE_W0}, {KonsentBuilding.SITE_U1, KonsentBuilding.SITE_W0},
        {KonsentBuilding.SITE_U0, KonsentBuilding.SITE_W1}, {KonsentBuilding.SITE_U1, KonsentBuilding.SITE_W1},
        {28, KonsentBuilding.SITE_W0}, {28, KonsentBuilding.SITE_W1}, {KonsentBuilding.SITE_U0, 11}, {KonsentBuilding.SITE_U1, 11},
        {0, 0}, {57, 0}, {0, 22}, {57, 22}, {28, 11}
    };

    private final Level level;
    private final RandomLevelSource terrain;
    /** Planned regions; a region without a site maps to null. */
    private final Map<Long, KonsentBuilding> planned = new HashMap<>();

    public KonsentSites(Level level, RandomLevelSource terrain) {
        this.level = level;
        this.terrain = terrain;
    }

    /** The building of region (rx, rz), or null if it has none. */
    public KonsentBuilding site(int rx, int rz) {
        long key = (long)rx << 32 ^ rz & 0xFFFFFFFFL;
        if (!this.planned.containsKey(key)) {
            this.planned.put(key, this.plan(rx, rz));
        }

        return this.planned.get(key);
    }

    private KonsentBuilding plan(int rx, int rz) {
        long seed = this.level.getSeed();
        Random random = new Random(seed ^ rx * 341873128712L ^ rz * 132897987541L ^ 0x4B6F6E73656E74L);
        if (random.nextInt(2) != 0) {
            return null;
        }

        int rotation = random.nextInt(4);
        int[] rel = KonsentBuilding.bounds(0, 0, rotation);
        int x = place(random, rx * REGION, rel[0], rel[2]);
        int z = place(random, rz * REGION, rel[1], rel[3]);
        int[] heights = new int[PROBES.length];
        for (int i = 0; i < PROBES.length; i++) {
            int[] p = PROBES[i];
            heights[i] = this.terrain.terrainHeight(KonsentBuilding.worldX(x, rotation, p[0], p[1]), KonsentBuilding.worldZ(z, rotation, p[0], p[1]));
            if (heights[i] < 64) {
                return null;
            }
        }

        Arrays.sort(heights);
        int base = Math.min(heights[heights.length / 2], 127 - KonsentBuilding.TOP);
        if (heights[heights.length - 1] - heights[0] > 6 || heights[heights.length - 1] > base + 7) {
            return null;
        }

        return new KonsentBuilding(this.level, x, base, z, rotation, random.nextLong());
    }

    /** An origin coordinate that keeps the site's relative extent lo..hi inside the region with its edge to spare. */
    private static int place(Random random, int regionStart, int lo, int hi) {
        int first = regionStart + EDGE - lo;
        int last = regionStart + REGION - 1 - EDGE - hi;
        return first + random.nextInt(last - first + 1);
    }

    private static boolean overlaps(int[] b, int x0, int z0, int x1, int z1) {
        return b[0] <= x1 && b[2] >= x0 && b[1] <= z1 && b[3] >= z0;
    }

    /** Draws the part of any site that lies in the world box x0..x1, z0..z1. */
    public void decorate(int x0, int z0, int x1, int z1) {
        for (int rx = Math.floorDiv(x0, REGION); rx <= Math.floorDiv(x1, REGION); rx++) {
            for (int rz = Math.floorDiv(z0, REGION); rz <= Math.floorDiv(z1, REGION); rz++) {
                KonsentBuilding site = this.site(rx, rz);
                if (site != null && overlaps(site.bounds(), x0, z0, x1, z1)) {
                    site.build(x0, z0, x1, z1);
                }
            }
        }
    }

    /** Whether the world box x0..x1, z0..z1 touches a site, which trees and lakes must then leave alone. */
    public boolean touches(int x0, int z0, int x1, int z1) {
        for (int rx = Math.floorDiv(x0, REGION); rx <= Math.floorDiv(x1, REGION); rx++) {
            for (int rz = Math.floorDiv(z0, REGION); rz <= Math.floorDiv(z1, REGION); rz++) {
                KonsentBuilding site = this.site(rx, rz);
                if (site != null && overlaps(site.bounds(), x0, z0, x1, z1)) {
                    return true;
                }
            }
        }

        return false;
    }

    /** The site nearest to block (x, z) within the given number of regions, or null. */
    public KonsentBuilding nearest(int x, int z, int regions) {
        KonsentBuilding best = null;
        long bestDist = Long.MAX_VALUE;
        int cx = Math.floorDiv(x, REGION);
        int cz = Math.floorDiv(z, REGION);
        for (int rx = cx - regions; rx <= cx + regions; rx++) {
            for (int rz = cz - regions; rz <= cz + regions; rz++) {
                KonsentBuilding site = this.site(rx, rz);
                if (site != null) {
                    long dx = site.worldX(28, 11) - x;
                    long dz = site.worldZ(28, 11) - z;
                    if (dx * dx + dz * dz < bestDist) {
                        bestDist = dx * dx + dz * dz;
                        best = site;
                    }
                }
            }
        }

        return best;
    }
}
