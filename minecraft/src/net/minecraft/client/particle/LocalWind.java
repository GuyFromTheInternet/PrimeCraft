package net.minecraft.client.particle;

import java.util.HashMap;
import java.util.Locale;
import java.util.Map;
import net.minecraft.client.renderer.Wind;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.LiquidTile;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.phys.AABB;
import util.Mth;

/**
 * The wind at a place, as the ground and the blocks round it leave it: the weather's wind ({@link Wind}, as it blows in
 * the open two metres up), slowed near the ground, sheltered by what stands upwind, stopped by what stands in its way,
 * and kept out of rooms and caves but for what their openings let in.
 * <ul>
 * <li><b>Near the ground.</b> The ground drags on the air, which slows toward it by the log of the height over the
 * ground's roughness (a tenth of a metre: grass, crops and the like). So a chip lying on the ground feels about a
 * quarter of the wind two metres up, and a leaf ten metres up half as much again.</li>
 * <li><b>Behind what stands upwind.</b> A wall, a house, a hedge or a hill shelters what lies behind it. The wind comes
 * over its top and down again some way behind it, so how sheltered a place is goes by how steeply the tops of what
 * stands upwind rise from it (the upwind slope that snow-drift models use), as measured behind windbreaks: right behind a
 * wall the air is all but still, ten times its height behind the wind is back to half, twenty times to five sixths, and
 * thirty times to nine tenths. Close behind a wall, near the ground, the air eddies back toward it. Three lines a block
 * apart look for what stands upwind, so a post shelters a narrow strip and a wall all of it.</li>
 * <li><b>How much a block holds back.</b> What a block holds back is the share of its square, seen from the wind, that
 * its solid shape fills: all of a stone block, half of a slab, a door edge on almost nothing; nothing of a flower, a
 * torch or a rail. Leaves, fences and construction netting let half the air through them, a scaffold's tubes most of
 * it; the air that gets through one block of them is held back again by the next.</li>
 * <li><b>Indoors.</b> Under a roof, no wind comes down from above: a wall joined to the roof keeps the air out
 * altogether, so a closed room or a cave is still. A window or a door to the wind lets a draught in along its line; with
 * no way out on the far side, the air that gets in has nowhere to go, and the draught is a third as strong as with one.
 * Under an open shelter, a porch or a roof on posts, the wind blows through.</li>
 * <li><b>Before a wall in the way.</b> The air slows from about the wall's height in front of it and parts at the face:
 * above two thirds of its height it goes up the face and over the top, below that down it to the ground. A post in the
 * way holds up the air along its own line only, of the three.</li>
 * </ul>
 * What is worked out for a place is kept for a few ticks: the blocks round it hardly change from tick to tick, and the
 * wind's way turns slowly. The gusts and lulls sweep through as the weather's wind carries them (see {@link Wind}).
 */
public final class LocalWind {
    /** How rough the ground is for the air, in metres (blocks): grass, crops and the like. */
    private static final float ROUGHNESS = 0.1F;
    /** The height above the ground the weather's wind is given for (see {@link Wind#SPEED}). */
    private static final float REFERENCE_HEIGHT = 2.0F;
    private static final float PROFILE_NORM = (float)Math.log(1.0 + REFERENCE_HEIGHT / ROUGHNESS);
    /** The most the wind high over the ground comes to, against the wind two metres up: some fifteen metres up. */
    private static final float PROFILE_MAX = 1.6F;
    /**
     * How far upwind what shelters a place is looked for, in blocks, a block at a time along the wind's way, which never
     * steps over a wall a block thick across it. The farthest count less over the last {@link #UPWIND_FADE}, so that a
     * shelter does not end at a line.
     */
    private static final int UPWIND = 64;
    private static final int UPWIND_FADE = 16;
    /** The slope of what stands upwind behind which the wind is a third gone (see {@link #lee}): its top ten times as far off as it is high. */
    private static final float LEE_SLOPE = 0.1F;
    /** How far downwind a wall in the way, or a way out from under a roof, is looked for. */
    private static final int AHEAD = 12;
    /** How high above a place a roof is looked for, and how high a wall's top. */
    private static final int UP = 12;
    /** How far below a place the ground is looked for. */
    private static final int DOWN = 16;
    /** How many ticks what is worked out for a place is kept: a second. */
    private static final int KEEP = 20;
    /** Deep behind a wall with no roof over it, the share of the wind that the air coming over its top still stirs up. */
    private static final float STIRRED = 0.1F;
    /** Close behind a wall, near the ground: the share of the wind it takes that eddies back toward it. */
    private static final float EDDY = 0.2F;
    /** Under a roof with no way out downwind: the share of the draught that still gets in. */
    private static final float DEAD_END = 0.35F;
    /** Of the air a wall in the way stops, the share that goes up or down its face. */
    private static final float ALONG_THE_FACE = 0.5F;
    /** How high up a wall the air that meets it parts, up or down, as a share of its height. */
    private static final float PARTING = 0.65F;

    private final Wind wind;
    /** What is worked out for each place, by block (see {@link #key}). */
    private final Map<Long, Place> places = new HashMap<>();
    private Level level;
    private int ticks;
    /** For the test harness: how many places have been worked out, and in how many nanoseconds, since {@link #cost} last told. */
    private int worked;
    private long nanos;
    private int since;

    /** What the ground and the blocks round a place do to the weather's wind there (see the class). */
    private static final class Place {
        /** The share of the weather's wind blowing on its way here; less than 0 where it eddies back. */
        float along;
        /** The share of the wind's speed turned up (or down, less than 0) before a wall in the way. */
        float up;
        /** The share of the wind that reaches here at all, for its gusts' up and down draughts. */
        float open;
        /** The height of the ground below. */
        float ground;
        /** Whether a block over the place keeps the wind from coming down. */
        boolean roofed;
        /** Whether the air that gets in under a roof here has a way out downwind. */
        boolean wayOut;
        /** When it was worked out. */
        int tick;
    }

    public LocalWind(Wind wind) {
        this.wind = wind;
    }

    /** The weather's wind this works from. */
    public Wind weather() {
        return this.wind;
    }

    /** Counts a tick, and forgets what was worked out too long ago, or in another world. */
    void tick(Level level) {
        this.ticks++;
        if (level != this.level) {
            this.level = level;
            this.places.clear();
        } else if (this.ticks % KEEP == 0) {
            this.places.values().removeIf(p -> this.ticks - p.tick >= KEEP);
        }
    }

    /** The air's velocity at x, y, z in blocks a tick, into out (x, y, z): see the class. */
    public void velocityAt(Level level, double x, double y, double z, float[] out) {
        this.wind.velocityAt(x, y, z, out);
        Place place = this.place(level, Mth.floor(x), Mth.floor(y), Mth.floor(z));
        float profile = profile((float)(y - place.ground));
        float speed = Mth.sqrt(out[0] * out[0] + out[2] * out[2]);
        out[0] *= place.along * profile;
        out[2] *= place.along * profile;
        out[1] = (out[1] * place.open + speed * place.up) * profile;
    }

    /** How strong the wind is at a height over the ground, against the wind two metres up: by the log of the height over the ground's roughness. */
    private static float profile(float height) {
        float h = Math.max(height, ROUGHNESS);
        return Math.min((float)Math.log(1.0 + h / ROUGHNESS) / PROFILE_NORM, PROFILE_MAX);
    }

    /**
     * For the test harness: the wind's speed on its way at x, y, z (or up, if up), in percent of the weather's wind there
     * in the open two metres up; less than 0 where it eddies back (or goes down). Worked out afresh, for blocks just set.
     */
    public float share(Level level, double x, double y, double z, boolean up) {
        this.places.remove(key(Mth.floor(x), Mth.floor(y), Mth.floor(z)));
        float[] free = new float[3];
        float[] here = new float[3];
        this.wind.velocityAt(x, y, z, free);
        this.velocityAt(level, x, y, z, here);
        float speed = Mth.sqrt(free[0] * free[0] + free[2] * free[2]);
        if (speed <= 0.0F) {
            return 0.0F;
        }

        float value = up ? here[1] : here[0] * this.wind.dirX() + here[2] * this.wind.dirZ();
        return value / speed * 100.0F;
    }

    /** For the test harness: how many places are kept, and how many were worked out a tick, taking how long, since it last told. */
    public String cost() {
        int ticks = Math.max(this.ticks - this.since, 1);
        String text = String.format(Locale.ROOT, "wind kept for %d places; worked out for %.1f a tick over the last %d ticks, %.3f ms a tick",
            this.places.size(), this.worked / (double)ticks, ticks, this.nanos / 1.0e6 / ticks);
        this.worked = 0;
        this.nanos = 0L;
        this.since = this.ticks;
        return text;
    }

    /** For the test harness: the wind at x, y, z, and what the ground and the blocks round it do to it. */
    public String describe(Level level, double x, double y, double z) {
        this.places.remove(key(Mth.floor(x), Mth.floor(y), Mth.floor(z)));
        float[] free = new float[3];
        float[] here = new float[3];
        this.wind.velocityAt(x, y, z, free);
        this.velocityAt(level, x, y, z, here);
        Place place = this.place(level, Mth.floor(x), Mth.floor(y), Mth.floor(z));
        float height = (float)(y - place.ground);
        return String.format(
            Locale.ROOT,
            "wind at %.2f %.2f %.2f: %.4f %.4f %.4f blocks a tick, against %.4f %.4f %.4f in the open 2 m up; on its way %.0f%%, up %.0f%%."
                + " Reaching here %.2f, on its way %.2f, up %.2f; %.2f over the ground (%.2f of the wind 2 m up)%s",
            x, y, z, here[0], here[1], here[2], free[0], free[1], free[2],
            this.share(level, x, y, z, false), this.share(level, x, y, z, true),
            place.open, place.along, place.up, height, profile(height),
            place.roofed ? place.wayOut ? "; under a roof, with a way out downwind" : "; under a roof, no way out downwind" : "");
    }

    /** What is worked out for the place x, y, z: kept for {@link #KEEP} ticks, in one world. */
    private Place place(Level level, int x, int y, int z) {
        if (level != this.level) {
            this.level = level;
            this.places.clear();
        }

        long key = key(x, y, z);
        Place place = this.places.get(key);
        if (place == null || this.ticks - place.tick >= KEEP) {
            long start = System.nanoTime();
            place = this.workOut(level, x, y, z);
            this.nanos += System.nanoTime() - start;
            this.worked++;
            place.tick = this.ticks;
            this.places.put(key, place);
        }

        return place;
    }

    private static long key(int x, int y, int z) {
        return ((long)x & 0x3FFFFFFL) << 38 | ((long)z & 0x3FFFFFFL) << 12 | (long)(y & 0xFFF);
    }

    /** Works out what the ground and the blocks round the place x, y, z do to the wind there (see the class). */
    private Place workOut(Level level, int x, int y, int z) {
        Place place = new Place();
        float dx = this.wind.dirX();
        float dz = this.wind.dirZ();
        float middle = y + 0.5F;
        place.ground = ground(level, x, y, z);
        place.roofed = roofed(level, x, y, z);
        // Upwind, along three lines a block apart: the most that what stands upwind takes from the wind here.
        float open = 0.0F;
        float leeDistance = 0.0F;
        float leeHeight = 0.0F;
        for (int lane = -1; lane <= 1; lane++) {
            float ox = x + 0.5F - dz * lane;
            float oz = z + 0.5F + dx * lane;
            // Whether the line has run under a roof all the way from here, so that no wind comes down onto it; and the
            // share of the air that comes through the blocks it has passed.
            boolean covered = place.roofed;
            float through = 1.0F;
            float taken = 0.0F;
            float distance = 0.0F;
            float height = 0.0F;
            for (int i = 1; i <= UPWIND; i++) {
                int cx = Mth.floor(ox - dx * i);
                int cz = Mth.floor(oz - dz * i);
                float hold = hold(level, cx, y, cz, dx, dz);
                if (hold <= 0.0F) {
                    covered = covered && roofed(level, cx, y, cz);
                    continue;
                }

                through *= 1.0F - hold;
                if (covered && through < 0.01F) {
                    // A wall joined to the roof over this side of it: no air comes this way.
                    taken = 1.0F;
                    break;
                }

                float h = top(level, cx, y, cz, dx, dz) - middle;
                float d = i - 0.5F;
                float fade = Math.min((UPWIND - i + 1) / (float)UPWIND_FADE, 1.0F);
                float t = (1.0F - through) * (1.0F - lee(h / d, covered)) * fade;
                if (t > taken) {
                    taken = t;
                    distance = d;
                    height = h;
                }

                if (through < 0.01F && h / d > 2.0F) {
                    // Nothing farther off shows over it.
                    break;
                }
            }

            open += (1.0F - taken) / 3.0F;
            if (lane == 0) {
                leeDistance = distance;
                leeHeight = height;
            }
        }

        // Downwind, along the three lines: the first block in the air's way along each stops it before it and turns it
        // along its face, a third of it for each line; and under a roof, the air that gets in needs a way out, along any.
        float along = 0.0F;
        float up = 0.0F;
        place.wayOut = !place.roofed;
        for (int lane = -1; lane <= 1; lane++) {
            float ox = x + 0.5F - dz * lane;
            float oz = z + 0.5F + dx * lane;
            float laneAlong = 1.0F;
            float laneUp = 0.0F;
            boolean met = false;
            boolean blocked = false;
            for (int i = 1; i <= AHEAD; i++) {
                int cx = Mth.floor(ox + dx * i);
                int cz = Mth.floor(oz + dz * i);
                float hold = hold(level, cx, y, cz, dx, dz);
                if (!met && hold > 0.0F) {
                    met = true;
                    float h = Math.max(top(level, cx, y, cz, dx, dz) - place.ground, 0.5F);
                    float reach = 0.5F + Math.min(h, 6.0F);
                    float g = Math.min((i - 0.5F) / reach, 1.0F);
                    g = 1.0F - hold * (1.0F - g * g * (3.0F - 2.0F * g));
                    float parting = Math.max(-1.0F, Math.min(((middle - place.ground) / h - PARTING) / (1.0F - PARTING), 1.0F));
                    laneAlong = g;
                    laneUp = (1.0F - g) * ALONG_THE_FACE * parting;
                    if (place.wayOut) {
                        break;
                    }
                }

                if (hold >= 1.0F) {
                    blocked = true;
                    break;
                }

                if (!place.wayOut && !roofed(level, cx, y, cz)) {
                    // Out from under the roof: the air can go up and away.
                    place.wayOut = true;
                    if (met) {
                        break;
                    }
                }
            }

            if (!blocked) {
                // Nothing in the way along the whole line: the air goes on through.
                place.wayOut = true;
            }

            along += laneAlong / 3.0F;
            up += laneUp / 3.0F;
        }

        if (!place.wayOut) {
            along *= DEAD_END;
        }

        float eddy = 0.0F;
        if (!place.roofed && leeHeight > 0.0F && leeDistance <= 3.0F * leeHeight && middle - place.ground <= Math.min(1.5F, leeHeight)) {
            eddy = EDDY * (1.0F - open);
        }

        place.open = open;
        place.along = open * along - eddy;
        place.up = open * up;
        return place;
    }

    /**
     * Behind something solid whose top rises from a place at the slope given (its height over the place against how far
     * off it is), the share of the wind that reaches the place: falling off as a bell curve in the slope, a third gone at
     * {@link #LEE_SLOPE}, fitted to the wind measured behind dense windbreaks (see the class); deep behind it, only the
     * air stirred up coming over its top, and under a roof, which keeps that from coming down, none.
     */
    private static float lee(float slope, boolean covered) {
        if (slope <= 0.0F) {
            return 1.0F;
        }

        float stirred = covered ? 0.0F : STIRRED;
        float q = slope / LEE_SLOPE;
        return stirred + (1.0F - stirred) * (float)Math.exp(-q * q);
    }

    /**
     * How much of the wind going the way dx, dz the block at x, y, z holds back: the share of its square, seen from the
     * wind, that its solid shape fills; for a block the air goes through, its own share (see {@link #porous}).
     */
    static float hold(Level level, int x, int y, int z, float dx, float dz) {
        int id = level.getTile(x, y, z);
        Tile tile = id > 0 ? Tile.tiles[id] : null;
        if (tile == null) {
            return 0.0F;
        }

        float porous = porous(tile);
        if (porous >= 0.0F) {
            return porous;
        }

        if (tile.isCubeShaped() && tile.material.blocksMotion()) {
            return 1.0F;
        }

        AABB box = tile.getAABB(level, x, y, z);
        if (box == null) {
            return 0.0F;
        }

        float wx = inside(box.x0, box.x1, x);
        float wz = inside(box.z0, box.z1, z);
        float across = (Math.abs(dz) * wx + Math.abs(dx) * wz) / Math.max(Math.abs(dx) + Math.abs(dz), 1.0E-4F);
        return across * inside(box.y0, box.y1, y);
    }

    /**
     * For a block the wind goes through, rather than round: the share of it the air does not get through. Leaves, as a
     * hedge or a tree's crown; a fence, posts and rails; construction netting, made to let half the wind through so that
     * a gale does not tear it down; a scaffold, a frame of thin tubes. -1 for the rest, held back by their solid shape.
     */
    private static float porous(Tile tile) {
        if (tile.material == Material.leaves || tile == Tile.fence || tile == Tile.netting) {
            return 0.5F;
        }

        return tile == Tile.scaffold ? 0.2F : -1.0F;
    }

    /** How much of the block from 'at' to 'at' + 1 the span from 'from' to 'to' fills. */
    private static float inside(double from, double to, int at) {
        return (float)Math.max(0.0, Math.min(to, at + 1.0) - Math.max(from, at));
    }

    /** The height of the top of what holds back the wind at x, y, z and over it, up to {@link #UP} blocks. */
    private static float top(Level level, int x, int y, int z, float dx, float dz) {
        int i = 1;
        while (i < UP && hold(level, x, y + i, z, dx, dz) > 0.0F) {
            i++;
        }

        int yy = y + i - 1;
        Tile tile = Tile.tiles[level.getTile(x, yy, z)];
        if (tile != null && porous(tile) < 0.0F && !tile.isCubeShaped()) {
            AABB box = tile.getAABB(level, x, yy, z);
            if (box != null) {
                return (float)Math.min(box.y1, yy + 1.0);
            }
        }

        return yy + 1.0F;
    }

    /**
     * Whether a block over x, y, z, within {@link #UP} blocks, keeps the wind from coming down: one whose solid shape
     * spans the whole block across, as a roof, a floor, a slab or a shut trapdoor does; not leaves or netting.
     */
    private static boolean roofed(Level level, int x, int y, int z) {
        for (int i = 1; i <= UP; i++) {
            int id = level.getTile(x, y + i, z);
            Tile tile = id > 0 ? Tile.tiles[id] : null;
            if (tile == null || porous(tile) >= 0.0F) {
                continue;
            }

            if (tile.isCubeShaped() && tile.material.blocksMotion()) {
                return true;
            }

            AABB box = tile.getAABB(level, x, y + i, z);
            if (box != null && inside(box.x0, box.x1, x) > 0.9F && inside(box.z0, box.z1, z) > 0.9F) {
                return true;
            }
        }

        return false;
    }

    /**
     * The height of the ground under x, y, z, from the place's own block down: the top of the first block there that the
     * air cannot go into (leaves count, a tree's crown being a ground the wind blows over), or of water; {@link #DOWN}
     * blocks below if none.
     */
    private static float ground(Level level, int x, int y, int z) {
        for (int i = 0; i <= DOWN; i++) {
            int yy = y - i;
            if (yy < 0) {
                break;
            }

            Material m = level.getMaterial(x, yy, z);
            if (m.isLiquid()) {
                return level.getMaterial(x, yy + 1, z) == m ? yy + 1.0F : yy + 1.0F - LiquidTile.getHeight(level.getData(x, yy, z));
            }

            int id = level.getTile(x, yy, z);
            Tile tile = id > 0 ? Tile.tiles[id] : null;
            if (tile == null) {
                continue;
            }

            if (tile.isCubeShaped() && tile.material.blocksMotion() || porous(tile) > 0.0F) {
                return yy + 1.0F;
            }

            AABB box = tile.getAABB(level, x, yy, z);
            if (box != null) {
                return (float)Math.min(box.y1, yy + 1.0);
            }
        }

        return y - DOWN;
    }
}
