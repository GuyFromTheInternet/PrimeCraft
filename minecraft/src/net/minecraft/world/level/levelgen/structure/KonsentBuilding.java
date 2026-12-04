package net.minecraft.world.level.levelgen.structure;

import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.Tile;

/**
 * ZhK Konsent, 2-ya Vladimirskaya ulitsa 10A, Perovo, Moscow: a 13-storey cream-brick block of flats whose construction
 * stopped in 2019, rebuilt at about 0.85 m a block in its abandoned state. The shape comes from the OSM footprint, the
 * facades from rectified Yandex street panoramas of April 2022, and the roof from a 2017 drone photo: the red-brick
 * ground floor, the two north bays with corner loggias and raised attics, the south loggia groups, the cantilevered
 * balconies at the south-west and south-east corners, the thin red bands, and around it all blue frame scaffolding,
 * standing on protective canopies except along the street, with torn netting, the debris chute and the yellow hoist
 * mast, and a fenced, overgrown site.
 * Heights are measured off the rectified elevations: storeys of 3.4 m, a 4.3 m ground floor, the parapet at 48 m.
 *
 * <p>Local coordinates: u runs along the building from its west end (0) to its east end (57); w runs across it from the
 * fronts of the north bays (0) to the south front (22); y is up from the ground floor slab (0). The building can be
 * turned in quarter turns.
 *
 * <p>{@link #build} draws only what lies in the box it is given, and every random choice is a hash of its position, so
 * the chunks that decorate a site can each draw their own share, in any order, and together make one building.
 */
public final class KonsentBuilding {
    /** Along u, west end to east end. */
    public static final int LENGTH = 58;
    /** The north fronts: of the bays, and of the ends and the centre between them. */
    public static final int NORTH = 0;
    public static final int RECESS = 2;
    /** The south front. */
    public static final int SOUTH = 22;
    /** The roof slab, and the highest block placed: the tops of the plant rooms. */
    public static final int ROOF = 53;
    public static final int TOP = ROOF + 6;
    /** The site, in local coordinates: levelled flat and fenced. */
    public static final int SITE_U0 = -10;
    public static final int SITE_U1 = 67;
    public static final int SITE_W0 = -13;
    public static final int SITE_W1 = 30;
    /** Width of the band around the site that is blended back into the natural ground. */
    public static final int BLEND = 6;

    private static final int[][] BAYS = {{6, 23}, {34, 51}};
    /** North: windows two blocks tall on storeys 2-13, as {first u, last u}. */
    private static final int[][] N_WINDOWS = {{2, 3}, {11, 12}, {25, 26}, {28, 29}, {31, 32}, {45, 46}, {53, 55}};
    /** North: the corner loggias at both ends of each bay, four wide, on storeys 2-13. */
    private static final int[] N_LOGGIAS = {6, 20, 34, 48};
    private static final int[][] N_SHOPS = {
        {2, 3}, {7, 8}, {11, 12}, {16, 17}, {21, 22}, {25, 26}, {28, 29}, {31, 32}, {35, 36}, {40, 41}, {45, 46}, {49, 50}, {53, 55}
    };
    /** South: windows two blocks tall on storeys 2-13. */
    private static final int[][] S_WINDOWS = {{3, 6}, {9, 10}, {13, 14}, {25, 26}, {37, 38}, {41, 41}, {43, 44}, {56, 56}};
    /** South: loggia groups {first u, last u, dividing fin} on storeys 3-13, with plain windows on storey 2. */
    private static final int[][] S_LOGGIAS = {{16, 23, 20}, {29, 34, 32}, {46, 54, 50}};
    private static final int[][] S_WINDOWS_2 = {{17, 18}, {21, 22}, {29, 30}, {33, 34}, {47, 48}, {52, 53}};
    private static final int[][] S_SHOPS = {
        {3, 5}, {9, 10}, {13, 14}, {17, 18}, {21, 22}, {25, 26}, {29, 30}, {33, 34}, {37, 38}, {43, 44}, {47, 48}, {52, 53}
    };
    /** West and east ends: windows two tall as {first w, last w}, doors to the corner balconies, ground-floor openings. */
    private static final int[][] W_WINDOWS = {{4, 4}, {8, 9}, {13, 14}, {21, 21}};
    private static final int[] W_DOOR = {18, 19};
    private static final int[][] W_SHOPS = {{6, 6}, {11, 11}, {14, 14}, {18, 19}};
    private static final int[][] E_WINDOWS = {{4, 4}, {8, 9}, {12, 13}, {20, 20}};
    private static final int[] E_DOOR = {17, 18};
    private static final int[][] E_SHOPS = {{5, 5}, {9, 9}, {13, 13}, {17, 17}};
    /**
     * Torn netting, what is left of it on the third to seventh floors: {face, first, last, top y, lowest y, cover}, the
     * cover being how much of the sheet still hangs, in percent of noise. Faces 0 N, 1 S, 2 W, 3 E.
     */
    private static final int[][] NET_SHEETS = {
        {3, 2, 22, 29, 10, 52}, {3, 5, 13, 38, 30, 22},
        {1, 1, 14, 22, 10, 48}, {1, 18, 26, 21, 10, 34}, {1, 37, 61, 24, 10, 48}
    };
    /** Trees: {u, w, height, kind} with kind 0 oak, 2 birch. */
    private static final int[][] TREES = {
        {3, 27, 16, 2}, {14, 28, 13, 0}, {25, 27, 18, 2}, {36, 28, 15, 2}, {47, 27, 17, 0}, {58, 28, 14, 2},
        {63, 6, 19, 2}, {64, 18, 18, 0}, {-6, 24, 14, 2}, {-6, 4, 11, 0}, {-5, -10, 10, 2}
    };
    private static final int[] GRAFFITI = {6, 15, 14, 3, 5, 10, 0, 4};

    private static final int AIR = 0;
    private static final int CREAM = Tile.creamBrick.id;
    /** Cream brick data with the thin red band across it. */
    private static final int BAND = 1;
    private static final int WINDOW = Tile.window.id;
    private static final int RED = Tile.redBrick.id;
    private static final int CONCRETE = Tile.stoneSlab.id;
    private static final int SLAB = Tile.stoneSlabHalf.id;
    private static final int WOOD_SLAB_DATA = 2;
    private static final int GLASS = Tile.glass.id;
    private static final int WOOL = Tile.cloth.id;
    private static final int TUBE = Tile.scaffold.id;
    private static final int NET = Tile.netting.id;
    private static final int DECK = Tile.deck.id;
    private static final int PLANKS = Tile.wood.id;
    private static final int STAIRS = Tile.stairs_stone.id;

    private static final int SITE_LEN_U = SITE_U1 - SITE_U0 + 1;
    private static final int SITE_LEN_W = SITE_W1 - SITE_W0 + 1;

    private final Level level;
    private final int ox;
    private final int oy;
    private final int oz;
    private final int rotation;
    private final long seed;
    /** Chebyshev distance from each site cell to the building's outline: 0 inside, capped at 9. */
    private final byte[] dist = new byte[SITE_LEN_U * SITE_LEN_W];
    private int clipX0;
    private int clipZ0;
    private int clipX1;
    private int clipZ1;

    /**
     * @param x, y, z the world position of local (0, 0, 0): the north-west corner of the building at ground floor
     *     level, the first block above the ground
     * @param rotation quarter turns clockwise, seen from above; 0 puts the north front facing north
     */
    public KonsentBuilding(Level level, int x, int y, int z, int rotation, long seed) {
        this.level = level;
        this.ox = x;
        this.oy = y;
        this.oz = z;
        this.rotation = rotation & 3;
        this.seed = seed;

        for (int u = SITE_U0; u <= SITE_U1; u++) {
            for (int w = SITE_W0; w <= SITE_W1; w++) {
                int d = 9;
                for (int r = 0; r < 9 && d == 9; r++) {
                    for (int du = -r; du <= r && d == 9; du++) {
                        for (int dw = -r; dw <= r; dw++) {
                            if ((Math.abs(du) == r || Math.abs(dw) == r) && occupied(u + du, w + dw)) {
                                d = r;
                                break;
                            }
                        }
                    }
                }

                this.dist[(u - SITE_U0) * SITE_LEN_W + w - SITE_W0] = (byte)d;
            }
        }
    }

    // ---------------------------------------------------------------- the frame

    public int worldX(int u, int w) {
        return worldX(this.ox, this.rotation, u, w);
    }

    public int worldZ(int u, int w) {
        return worldZ(this.oz, this.rotation, u, w);
    }

    static int worldX(int ox, int rotation, int u, int w) {
        switch (rotation & 3) {
            case 1:
                return ox - w;
            case 2:
                return ox - u;
            case 3:
                return ox + w;
            default:
                return ox + u;
        }
    }

    static int worldZ(int oz, int rotation, int u, int w) {
        switch (rotation & 3) {
            case 1:
                return oz + u;
            case 2:
                return oz - w;
            case 3:
                return oz - u;
            default:
                return oz + w;
        }
    }

    public int baseY() {
        return this.oy;
    }

    public int rotation() {
        return this.rotation;
    }

    /** The world box {x0, z0, x1, z1} that the site and its blended margin cover. */
    public int[] bounds() {
        return bounds(this.ox, this.oz, this.rotation);
    }

    /** The world box {x0, z0, x1, z1} covered by a site whose origin is at (x, z), turned by rotation. */
    public static int[] bounds(int x, int z, int rotation) {
        int u0 = SITE_U0 - BLEND;
        int u1 = SITE_U1 + BLEND;
        int w0 = SITE_W0 - BLEND;
        int w1 = SITE_W1 + BLEND;
        int xa = worldX(x, rotation, u0, w0);
        int xb = worldX(x, rotation, u1, w1);
        int za = worldZ(z, rotation, u0, w0);
        int zb = worldZ(z, rotation, u1, w1);
        return new int[]{Math.min(xa, xb), Math.min(za, zb), Math.max(xa, xb), Math.max(za, zb)};
    }

    /** The slab of storey n: 1 is the ground floor, five blocks tall, 14 the roof; the storeys between are four. */
    public static int slab(int n) {
        return n <= 1 ? 0 : 5 + 4 * (n - 2);
    }

    static boolean inBay(int u) {
        return u >= BAYS[0][0] && u <= BAYS[0][1] || u >= BAYS[1][0] && u <= BAYS[1][1];
    }

    static boolean inFootprint(int u, int w) {
        return u >= 0 && u < LENGTH && (w >= RECESS && w <= SOUTH || w >= NORTH && w < RECESS && inBay(u));
    }

    /** The cantilevered balconies off the west and east ends at their south corners. */
    static boolean inCornerBalconies(int u, int w) {
        return (u == -2 || u == -1) && w >= 17 && w <= 22 || (u == LENGTH || u == LENGTH + 1) && w >= 16 && w <= 21;
    }

    static boolean occupied(int u, int w) {
        return inFootprint(u, w) || inCornerBalconies(u, w);
    }

    private int dist(int u, int w) {
        if (u < SITE_U0 || u > SITE_U1 || w < SITE_W0 || w > SITE_W1) {
            return 9;
        }

        return this.dist[(u - SITE_U0) * SITE_LEN_W + w - SITE_W0];
    }

    /** A hash of the position and salt, in [0, 1). */
    private double rand(int u, int y, int w, int salt) {
        long h = this.seed;
        h = mix(h ^ u * 0x9E3779B97F4A7C15L);
        h = mix(h ^ y * 0xC2B2AE3D27D4EB4FL);
        h = mix(h ^ w * 0x165667B19E3779F9L);
        h = mix(h ^ salt * 0xD6E8FEB86659FD93L);
        return (h >>> 11) * 0x1.0p-53;
    }

    private static long mix(long z) {
        z = (z ^ z >>> 30) * 0xBF58476D1CE4E5B9L;
        z = (z ^ z >>> 27) * 0x94D049BB133111EBL;
        return z ^ z >>> 31;
    }

    private boolean inClip(int u, int w) {
        int x = this.worldX(u, w);
        int z = this.worldZ(u, w);
        return x >= this.clipX0 && x <= this.clipX1 && z >= this.clipZ0 && z <= this.clipZ1;
    }

    private void set(int u, int y, int w, int id, int data) {
        int wy = y + this.oy;
        if (wy >= 0 && wy < 128 && this.inClip(u, w)) {
            this.level.setTileAndDataNoUpdate(this.worldX(u, w), wy, this.worldZ(u, w), id, data);
        }
    }

    private void set(int u, int y, int w, int id) {
        this.set(u, y, w, id, 0);
    }

    private void fill(int u0, int y0, int w0, int u1, int y1, int w1, int id, int data) {
        for (int u = u0; u <= u1; u++) {
            for (int w = w0; w <= w1; w++) {
                if (this.inClip(u, w)) {
                    for (int y = y0; y <= y1; y++) {
                        this.set(u, y, w, id, data);
                    }
                }
            }
        }
    }

    /** The stair data for steps that climb towards local direction (du, dw). */
    private int stairData(int du, int dw) {
        int dx = this.worldX(du, dw) - this.worldX(0, 0);
        int dz = this.worldZ(du, dw) - this.worldZ(0, 0);
        return dx > 0 ? 0 : dx < 0 ? 1 : dz > 0 ? 2 : 3;
    }

    // ---------------------------------------------------------------- building it

    /** Draws everything of the site that lies in the world box x0..x1, z0..z1 (inclusive). */
    public void build(int x0, int z0, int x1, int z1) {
        int[] b = this.bounds();
        this.clipX0 = Math.max(x0, b[0]);
        this.clipZ0 = Math.max(z0, b[1]);
        this.clipX1 = Math.min(x1, b[2]);
        this.clipZ1 = Math.min(z1, b[3]);
        if (this.clipX0 > this.clipX1 || this.clipZ0 > this.clipZ1) {
            return;
        }

        this.levelGround();
        this.yardGround();
        this.floorsAndWalls();
        this.northFront();
        this.southFront();
        this.ends();
        this.roof();
        this.core();
        this.interior();
        this.scaffolding();
        this.netting();
        this.chuteAndHoist();
        this.fences();
        this.yardProps();
        this.vegetation();
    }

    /** The top block of natural ground in a world column, ignoring plants and trees: its y, or -1. */
    private int naturalSurface(int x, int z) {
        for (int y = 127; y > 0; y--) {
            int id = this.level.getTile(x, y, z);
            if (id != 0 && !isPlantOrTree(id)) {
                return y;
            }
        }

        return -1;
    }

    private static boolean isPlantOrTree(int id) {
        return id == Tile.treeTrunk.id
            || id == Tile.leaves.id
            || id == Tile.tallgrass.id
            || id == Tile.deadBush.id
            || id == Tile.flower.id
            || id == Tile.rose.id
            || id == Tile.mushroom1.id
            || id == Tile.mushroom2.id
            || id == Tile.reeds.id
            || id == Tile.cactus.id
            || id == Tile.topSnow.id
            || id == Tile.pumpkin.id
            || id == Tile.sapling.id;
    }

    private static boolean isLooseGround(int id) {
        return id == 0 || isPlantOrTree(id) || id == Tile.water.id || id == Tile.calmWater.id || id == Tile.lava.id || id == Tile.calmLava.id
            || id == Tile.ice.id || id == Tile.snow.id;
    }

    /** Levels the site to the ground floor, cutting and filling, and eases the margin back to the natural ground. */
    private void levelGround() {
        int ground = this.oy - 1;
        for (int u = SITE_U0 - BLEND; u <= SITE_U1 + BLEND; u++) {
            for (int w = SITE_W0 - BLEND; w <= SITE_W1 + BLEND; w++) {
                if (!this.inClip(u, w)) {
                    continue;
                }

                int x = this.worldX(u, w);
                int z = this.worldZ(u, w);
                int edge = Math.max(Math.max(SITE_U0 - u, u - SITE_U1), Math.max(SITE_W0 - w, w - SITE_W1));
                int natural = this.naturalSurface(x, z);
                if (natural < 0) {
                    natural = ground;
                }

                int top = this.level.getTile(x, natural, z);
                int cover = top == Tile.sand.id || top == Tile.sandStone.id ? Tile.sand.id : Tile.grass.id;
                int target = ground;
                if (edge > 0) {
                    target = (int)Math.round(ground + (natural - ground) * (edge / (double)(BLEND + 1)));
                    if (target < natural && this.level.getTile(x, natural + 1, z) == Tile.treeTrunk.id) {
                        target = natural;
                    }
                }

                if (edge <= 0) {
                    for (int y = 127; y > target; y--) {
                        if (this.level.getTile(x, y, z) != 0) {
                            this.level.setTileAndDataNoUpdate(x, y, z, 0, 0);
                        }
                    }
                } else {
                    for (int y = natural; y > target; y--) {
                        this.level.setTileAndDataNoUpdate(x, y, z, 0, 0);
                    }
                }

                for (int y = target; y > target - 12 && y > 0; y--) {
                    int id = this.level.getTile(x, y, z);
                    if (y < target && !isLooseGround(id)) {
                        break;
                    }

                    this.level.setTileAndDataNoUpdate(x, y, z, y == target ? cover : cover == Tile.sand.id ? Tile.sand.id : Tile.dirt.id, 0);
                }
            }
        }
    }

    /** Gravel and dirt where the site was worked, grass further out, a trodden path from the gate. */
    private void yardGround() {
        for (int u = SITE_U0; u <= SITE_U1; u++) {
            for (int w = SITE_W0; w <= SITE_W1; w++) {
                if (!this.inClip(u, w)) {
                    continue;
                }

                int d = this.dist(u, w);
                if (d == 0) {
                    this.fill(u, -4, w, u, -1, w, CONCRETE, 0);
                    continue;
                }

                double r = this.rand(u, -1, w, 1);
                boolean path = u >= 27 && u <= 30 && w < 0;
                int id;
                if (d <= 2 || path && r < 0.8) {
                    id = r < 0.5 ? Tile.gravel.id : Tile.dirt.id;
                } else if (d <= 5) {
                    id = r < 0.3 ? Tile.dirt.id : r < 0.45 ? Tile.gravel.id : Tile.grass.id;
                } else {
                    id = r < 0.07 ? Tile.dirt.id : Tile.grass.id;
                }

                if (id == Tile.grass.id && this.level.getTile(this.worldX(u, w), this.oy - 1, this.worldZ(u, w)) == Tile.sand.id) {
                    id = Tile.sand.id;
                }

                this.set(u, -1, w, id);
                this.set(u, -2, w, id == Tile.gravel.id ? Tile.gravel.id : Tile.dirt.id);
            }
        }
    }

    // ---------------------------------------------------------------- the shell

    private static boolean between(int v, int[][] ranges) {
        for (int[] r : ranges) {
            if (v >= r[0] && v <= r[1]) {
                return true;
            }
        }

        return false;
    }

    /** Glass while it lasts on the lower floors, an empty opening higher up. */
    private int pane(int u, int y, int w, int storey, int glazedUpTo) {
        return storey <= glazedUpTo && this.rand(u, y, w, 2) > 0.22 ? WINDOW : AIR;
    }

    /** What closes a ground-floor opening: mostly nothing, now and then boards or a mesh grille. */
    private void shopOpening(int u, int y, int w) {
        double r = this.rand(u, 1, w, 3);
        if (r < 0.14) {
            this.set(u, y, w, PLANKS);
        } else if (r < 0.24) {
            this.set(u, y, w, NET, 1);
        } else {
            this.set(u, y, w, AIR);
        }
    }

    /** Floor slabs, and the outer walls as solid brick with their bands; the fronts then cut their openings. */
    private void floorsAndWalls() {
        for (int n = 1; n <= 13; n++) {
            int ys = slab(n);
            int top = slab(n + 1) - 1;
            for (int u = 0; u < LENGTH; u++) {
                for (int w = NORTH; w <= SOUTH; w++) {
                    if (!inFootprint(u, w) || !this.inClip(u, w)) {
                        continue;
                    }

                    boolean edge = false;
                    for (int du = -1; du <= 1 && !edge; du++) {
                        for (int dw = -1; dw <= 1; dw++) {
                            if (!inFootprint(u + du, w + dw)) {
                                edge = true;
                                break;
                            }
                        }
                    }

                    if (!edge) {
                        this.set(u, ys, w, CONCRETE);
                        continue;
                    }

                    boolean south = w == SOUTH;
                    boolean north = w == NORTH || w == RECESS && !inBay(u);
                    for (int y = ys; y <= top; y++) {
                        if (n == 1 || n == 2 && y == ys) {
                            this.set(u, y, w, RED);
                        } else if (y == ys && n == 3 && !north) {
                            this.set(u, y, w, CONCRETE);
                        } else {
                            this.set(u, y, w, CREAM, y == ys && !south ? BAND : 0);
                        }
                    }
                }
            }
        }

        // graffiti on the ground floor, where anyone can reach
        for (int u = -1; u <= LENGTH; u++) {
            for (int w = -1; w <= SOUTH + 1; w++) {
                if (inFootprint(u, w) || !this.inClip(u, w)) {
                    continue;
                }

                for (int[] d : new int[][]{{1, 0}, {-1, 0}, {0, 1}, {0, -1}}) {
                    int bu = u + d[0];
                    int bw = w + d[1];
                    if (!inFootprint(bu, bw)) {
                        continue;
                    }

                    for (int y = 1; y <= 3; y++) {
                        if (this.rand(bu, y, bw, 4) < 0.07) {
                            this.set(bu, y, bw, WOOL, GRAFFITI[(int)(this.rand(bu, y, bw, 5) * GRAFFITI.length)]);
                        }
                    }
                }
            }
        }
    }

    private void northFront() {
        for (int u = 0; u < LENGTH; u++) {
            int w = inBay(u) ? NORTH : RECESS;
            if (between(u, N_SHOPS)) {
                for (int y = 1; y <= 4; y++) {
                    this.shopOpening(u, y, w);
                }

                this.set(u, 5, w, CONCRETE);
            }

            if (between(u, N_WINDOWS)) {
                for (int n = 2; n <= 13; n++) {
                    int ys = slab(n);
                    for (int y = ys + 2; y <= ys + 3; y++) {
                        this.set(u, y, w, this.pane(u, y, w, n, 6));
                    }
                }
            }
        }

        // corner loggias at the ends of the bays: open two deep, a thin slab, a door in the wall behind
        for (int c : N_LOGGIAS) {
            for (int n = 2; n <= 13; n++) {
                int ys = slab(n);
                for (int u = c; u < c + 4; u++) {
                    for (int w = NORTH; w < RECESS; w++) {
                        this.set(u, ys, w, SLAB, 0);
                        for (int y = ys + 1; y <= ys + 3; y++) {
                            this.set(u, y, w, AIR);
                        }
                    }

                    this.set(u, ys, RECESS, CONCRETE);
                    boolean door = u == c + 1 || u == c + 2;
                    for (int y = ys + 1; y <= ys + 3; y++) {
                        this.set(u, y, RECESS, door ? this.pane(u, y, RECESS, n, 6) : CREAM);
                    }
                }
            }
        }
    }

    private void southFront() {
        for (int u = 0; u < LENGTH; u++) {
            if (between(u, S_SHOPS)) {
                for (int y = 1; y <= 4; y++) {
                    this.shopOpening(u, y, SOUTH);
                }

                this.set(u, 5, SOUTH, CONCRETE);
            }

            for (int n = 2; n <= 13; n++) {
                if (between(u, S_WINDOWS) || n == 2 && between(u, S_WINDOWS_2)) {
                    int ys = slab(n);
                    for (int y = ys + 2; y <= ys + 3; y++) {
                        this.set(u, y, SOUTH, this.pane(u, y, SOUTH, n, 7));
                    }
                }
            }
        }

        // loggias: recessed one block behind the front, their slabs standing one block out, a fin between pairs
        for (int[] g : S_LOGGIAS) {
            for (int n = 3; n <= 13; n++) {
                int ys = slab(n);
                for (int u = g[0]; u <= g[1]; u++) {
                    if (u == g[2]) {
                        this.fill(u, ys, SOUTH - 1, u, ys + 3, SOUTH + 1, CREAM, 0);
                        continue;
                    }

                    int a = u < g[2] ? g[0] : g[2] + 1;
                    int b = u < g[2] ? g[2] - 1 : g[1];
                    int door = a + (b - a - 1) / 2;
                    this.set(u, ys, SOUTH - 1, CONCRETE);
                    this.set(u, ys, SOUTH, SLAB, 0);
                    this.set(u, ys, SOUTH + 1, SLAB, 0);
                    for (int y = ys + 1; y <= ys + 3; y++) {
                        this.set(u, y, SOUTH, AIR);
                        this.set(u, y, SOUTH - 1, u == door || u == door + 1 ? this.pane(u, y, SOUTH - 1, n, 7) : CREAM);
                    }
                }
            }
        }
    }

    /** The west and east ends: windows, the doors to the cantilevered corner balconies, and the balconies. */
    private void ends() {
        for (int side = 0; side < 2; side++) {
            int u = side == 0 ? 0 : LENGTH - 1;
            int out = side == 0 ? -1 : 1;
            int[][] windows = side == 0 ? W_WINDOWS : E_WINDOWS;
            int[] door = side == 0 ? W_DOOR : E_DOOR;
            int[][] shops = side == 0 ? W_SHOPS : E_SHOPS;
            int b0 = side == 0 ? 17 : 16;
            for (int w = RECESS; w <= SOUTH; w++) {
                if (between(w, shops)) {
                    int y0 = side == 0 ? 1 : 2;
                    for (int y = y0; y <= 3; y++) {
                        this.shopOpening(u, y, w);
                    }

                    this.set(u, 4, w, CONCRETE);
                }

                for (int n = 2; n <= 13; n++) {
                    int ys = slab(n);
                    boolean isDoor = w >= door[0] && w <= door[1];
                    if (isDoor && n >= 3) {
                        for (int y = ys + 1; y <= ys + 3; y++) {
                            this.set(u, y, w, this.pane(u, y, w, n, 6));
                        }
                    } else if (between(w, windows) || isDoor) {
                        for (int y = ys + 2; y <= ys + 3; y++) {
                            this.set(u, y, w, this.pane(u, y, w, n, 6));
                        }
                    }
                }
            }

            for (int n = 3; n <= 13; n++) {
                int ys = slab(n);
                for (int w = b0; w <= b0 + 5; w++) {
                    this.set(u + out, ys, w, SLAB, 0);
                    this.set(u + 2 * out, ys, w, SLAB, 0);
                }
            }
        }
    }

    /** The roof: the slab with its membrane, the parapet with a red band and coping, the bays' attics, the boxes on top. */
    private void roof() {
        for (int u = 0; u < LENGTH; u++) {
            for (int w = NORTH; w <= SOUTH; w++) {
                if (!inFootprint(u, w)) {
                    continue;
                }

                boolean edge = false;
                for (int du = -1; du <= 1 && !edge; du++) {
                    for (int dw = -1; dw <= 1; dw++) {
                        if (!inFootprint(u + du, w + dw)) {
                            edge = true;
                            break;
                        }
                    }
                }

                if (edge) {
                    this.set(u, ROOF, w, CREAM);
                    this.set(u, ROOF + 1, w, CREAM, BAND);
                    this.set(u, ROOF + 2, w, CREAM);
                    this.set(u, ROOF + 3, w, SLAB, 0);
                } else {
                    this.set(u, ROOF, w, CONCRETE);
                    this.set(u, ROOF + 1, w, WOOL, 7);
                }
            }
        }

        // the raised attics over the north bays
        for (int[] bay : BAYS) {
            this.attic(bay[0], bay[1], NORTH, NORTH + 3);
        }

        // plant rooms behind the bay attics
        this.box(BAYS[0][0] + 4, NORTH + 4, BAYS[0][0] + 13, NORTH + 9, ROOF + 2, ROOF + 6);
        this.box(BAYS[1][0] + 4, NORTH + 4, BAYS[1][0] + 13, NORTH + 9, ROOF + 2, ROOF + 6);
        // vents and a little left-behind clutter
        int[][] vents = {{4, 12}, {22, 17}, {36, 15}, {54, 12}, {14, 19}, {44, 19}};
        for (int[] v : vents) {
            this.set(v[0], ROOF + 2, v[1], CONCRETE);
            this.set(v[0], ROOF + 3, v[1], SLAB, 0);
        }

        int[][] pallets = {{8, 14}, {9, 14}, {40, 12}, {48, 16}, {49, 16}};
        for (int[] p : pallets) {
            this.set(p[0], ROOF + 2, p[1], SLAB, WOOD_SLAB_DATA);
        }

        this.set(17, ROOF + 2, 13, Tile.gravel.id);
        this.set(18, ROOF + 2, 13, Tile.gravel.id);
        this.set(41, ROOF + 2, 17, Tile.gravel.id);
    }

    /** A bay's raised attic: a parapet block on the front with a red band under a concrete cornice that juts out. */
    private void attic(int u0, int u1, int w0, int w1) {
        for (int u = u0; u <= u1; u++) {
            for (int w = w0; w <= w1; w++) {
                boolean rim = u == u0 || u == u1 || w == w0 || w == w1;
                if (rim) {
                    this.set(u, ROOF + 1, w, CREAM);
                    this.set(u, ROOF + 2, w, CREAM);
                    this.set(u, ROOF + 3, w, CREAM, w == w1 ? 0 : BAND);
                }

                this.set(u, ROOF + 4, w, CONCRETE);
            }
        }

        for (int u = u0 - 1; u <= u1 + 1; u++) {
            this.set(u, ROOF + 4, w0 - 1, SLAB, 0);
        }

        for (int w = w0; w <= w1; w++) {
            this.set(u0 - 1, ROOF + 4, w, SLAB, 0);
            this.set(u1 + 1, ROOF + 4, w, SLAB, 0);
        }
    }

    /** A box on the roof: brick walls, a concrete top. */
    private void box(int u0, int w0, int u1, int w1, int y0, int y1) {
        for (int u = u0; u <= u1; u++) {
            for (int w = w0; w <= w1; w++) {
                boolean rim = u == u0 || u == u1 || w == w0 || w == w1;
                for (int y = y0; y < y1; y++) {
                    this.set(u, y, w, rim ? CREAM : AIR);
                }

                this.set(u, y1, w, rim ? CONCRETE : WOOL, rim ? 0 : 7);
            }
        }
    }

    // ---------------------------------------------------------------- inside

    /** The stair core: concrete walls, switchback stairs from the ground floor to the roof, a door on every floor. */
    private void core() {
        int u0 = 25;
        int u1 = 32;
        int w0 = 9;
        int w1 = 14;
        int top = ROOF + 3;
        for (int u = u0; u <= u1; u++) {
            for (int w = w0; w <= w1; w++) {
                boolean rim = u == u0 || u == u1 || w == w0 || w == w1;
                for (int y = 1; y <= top; y++) {
                    this.set(u, y, w, rim ? CONCRETE : AIR);
                }

                this.set(u, top + 1, w, CONCRETE);
            }
        }

        for (int n = 1; n <= 14; n++) {
            int ys = slab(n);
            for (int w = 10; w <= 11; w++) {
                for (int y = ys + 1; y <= ys + 3; y++) {
                    this.set(u0, y, w, AIR);
                }
            }
        }

        int up = this.stairData(1, 0);
        int down = this.stairData(-1, 0);
        int landing = 0;
        this.landing(26, 27, landing);
        // two half flights a storey; the ground floor is a block taller, so its second flight ends a step below the landing
        while (landing < ROOF) {
            int mid = landing + 2;
            for (int w = 10; w <= 11; w++) {
                this.set(28, landing + 1, w, STAIRS, up);
                this.set(29, landing + 2, w, STAIRS, up);
            }

            this.landing(30, 31, mid);
            for (int w = 12; w <= 13; w++) {
                this.set(29, mid + 1, w, STAIRS, down);
                this.set(28, mid + 2, w, STAIRS, down);
            }

            landing = landing == 0 ? slab(2) : mid + 2;
            this.landing(26, 27, landing);
        }
    }

    private void landing(int u0, int u1, int y) {
        this.fill(u0, y, 10, u1, y, 13, CONCRETE, 0);
    }

    /** Columns of the frame, and what was left lying about. */
    private void interior() {
        for (int n = 1; n <= 13; n++) {
            int ys = slab(n);
            int top = slab(n + 1) - 1;
            for (int u = 6; u < LENGTH - 1; u += 6) {
                for (int w = 7; w <= 16; w += 9) {
                    if (u >= 24 && u <= 33) {
                        continue;
                    }

                    for (int y = ys + 1; y <= top; y++) {
                        this.set(u, y, w, CONCRETE);
                    }
                }
            }

            for (int u = 2; u < LENGTH - 2; u++) {
                for (int w = RECESS + 2; w <= SOUTH - 2; w++) {
                    if (u >= 24 && u <= 33 && w >= 8 && w <= 15 || !this.inClip(u, w)) {
                        continue;
                    }

                    double r = this.rand(u, ys, w, 6);
                    if (r < 0.010) {
                        this.set(u, ys + 1, w, Tile.gravel.id);
                    } else if (r < 0.022) {
                        this.set(u, ys + 1, w, SLAB, WOOD_SLAB_DATA);
                    } else if (r < 0.026) {
                        this.set(u, ys + 1, w, CREAM);
                        this.set(u, ys + 2, w, CREAM);
                    } else if (r < 0.031) {
                        this.set(u, top, w, Tile.web.id);
                    }
                }
            }
        }
    }

    // ---------------------------------------------------------------- the abandoned site

    private boolean scaffoldPlane(int u, int w) {
        return this.dist(u, w) == 2 && !(w == NORTH - 2 && u >= 6 && u <= 9);
    }

    private boolean scaffoldPost(int u, int w) {
        boolean e = this.scaffoldPlane(u + 1, w);
        boolean west = this.scaffoldPlane(u - 1, w);
        boolean n = this.scaffoldPlane(u, w - 1);
        boolean s = this.scaffoldPlane(u, w + 1);
        boolean alongU = e || west;
        boolean alongW = n || s;
        if (alongU && alongW || !alongU && !alongW) {
            return true;
        }

        return alongU ? Math.floorMod(u, 3) == 0 || !(e && west) : Math.floorMod(w, 3) == 0 || !(n && s);
    }

    /** Which front a cell outside the building faces: 0 north, 1 south, 2 west, 3 east. */
    private static int face(int u, int w) {
        if (w < RECESS) {
            return 0;
        } else if (w > SOUTH) {
            return 1;
        } else {
            return u < LENGTH / 2 ? 2 : 3;
        }
    }

    /** The outward direction {du, dw} of each front. */
    private static final int[][] OUT = {{0, -1}, {0, 1}, {-1, 0}, {1, 0}};

    /** Whether a cell in front of the south front holds a loggia slab or fin, which the scaffolding leaves alone. */
    private static boolean loggiaFront(int u, int w) {
        return w == SOUTH + 1 && between(u, S_LOGGIAS);
    }

    /** Whether the scaffold post at (u, w) on front f carries a canopy bracket: it does where the scaffold runs straight. */
    private boolean bracket(int u, int w, int f) {
        int[] o = OUT[f];
        return this.dist(u, w) == 2 && face(u, w) == f && this.scaffoldPlane(u, w) && this.scaffoldPost(u, w)
            && this.scaffoldPlane(u + o[1], w + o[0]) && this.scaffoldPlane(u - o[1], w - o[0]);
    }

    /** The slab whose protective canopy the scaffold on front f stands on, or -1 where it stands on the ground. */
    private static int canopy(int f) {
        return f == 0 ? -1 : f == 2 ? slab(2) : slab(3);
    }

    /**
     * Frame scaffolding two blocks out all round, posts every three blocks and ledgers every two, boards on the
     * ledgers. On the street side it stands on the ground; elsewhere it stands on a protective canopy over the ground
     * floor, at the second floor on the west end and the third on the south and east: boards on brackets out from the
     * slab, which keep the ground floor clear.
     */
    private void scaffolding() {
        int height = ROOF + 4;
        for (int u = SITE_U0; u <= SITE_U1; u++) {
            for (int w = SITE_W0; w <= SITE_W1; w++) {
                if (!this.inClip(u, w)) {
                    continue;
                }

                int d = this.dist(u, w);
                int f = face(u, w);
                int canopy = canopy(f);
                if (d == 2 && this.scaffoldPlane(u, w)) {
                    boolean post = this.scaffoldPost(u, w);
                    for (int y = Math.max(canopy, 0); y <= height; y++) {
                        if (post || (y & 1) == 1) {
                            this.set(u, y, w, TUBE, 0);
                        }
                    }
                }

                if (d < 1 || d > 4) {
                    continue;
                }

                // the canopy's brackets, out from the wall under each post, and its boards from the wall to past the scaffold
                if (f != 0) {
                    int[] o = OUT[f];
                    if (this.bracket(u - (d - 2) * o[0], w - (d - 2) * o[1], f)) {
                        this.set(u, canopy - 1, w, TUBE, 0);
                    }

                    if (d != 2 && !loggiaFront(u, w)) {
                        this.set(u, canopy, w, DECK);
                    }
                }

                boolean hoist = u >= 6 && u <= 9 && w == NORTH - 1;
                if (d == 1 && !hoist && !loggiaFront(u, w)) {
                    // most boards are gone from the decks: fewest on the street side
                    double kept = f == 0 ? 0.12 : f == 1 ? 0.22 : 0.4;
                    for (int n = 3; n <= 13; n++) {
                        int ys = slab(n);
                        if (ys != canopy && this.rand(u, ys, w, 7) < kept) {
                            this.set(u, ys, w, DECK);
                        }
                    }

                    // and a few loose ones left on the ledgers between the decks of the two ends
                    for (int y = slab(4) + 2; f >= 2 && y < ROOF; y += 4) {
                        if (this.rand(u, y, w, 8) < 0.05) {
                            this.set(u, y, w, DECK);
                        }
                    }
                }
            }
        }
    }

    /** Smooth value noise in [0, 1) over cells of size sa by sb. */
    private double noise(int a, int b, int salt, int sa, int sb) {
        int ca = Math.floorDiv(a, sa);
        int cb = Math.floorDiv(b, sb);
        double fa = (a - ca * sa) / (double)sa;
        double fb = (b - cb * sb) / (double)sb;
        fa = fa * fa * (3.0 - 2.0 * fa);
        fb = fb * fb * (3.0 - 2.0 * fb);
        double v0 = this.rand(ca, cb, 0, salt) + (this.rand(ca + 1, cb, 0, salt) - this.rand(ca, cb, 0, salt)) * fa;
        double v1 = this.rand(ca, cb + 1, 0, salt) + (this.rand(ca + 1, cb + 1, 0, salt) - this.rand(ca, cb + 1, 0, salt)) * fa;
        return v0 + (v1 - v0) * fb;
    }

    /** The cell of the netting ring (three out) on front f at position s along it, as {u, w}, or null. */
    private int[] netCell(int f, int s) {
        for (int a = -12; a <= 12; a++) {
            int u = f <= 1 ? s : f == 2 ? -a - 1 : LENGTH + a;
            int w = f <= 1 ? (f == 0 ? -a - 1 : SOUTH + a) : s;
            if (this.dist(u, w) == 3 && face(u, w) == f) {
                return new int[]{u, w};
            }
        }

        return null;
    }

    /** Netting hung outside the scaffold: what is left of it hangs in torn strips, ragged at the bottom. */
    private void netting() {
        for (int[] sheet : NET_SHEETS) {
            int f = sheet[0];
            double cover = sheet[5] / 100.0;
            for (int s = sheet[1]; s <= sheet[2]; s++) {
                int[] cell = this.netCell(f, s);
                if (cell == null) {
                    continue;
                }

                int tatter = 0;
                for (int y = sheet[3]; y >= sheet[4]; y--) {
                    boolean patch = this.noise(s, y, 30 + f, 3, 6) < cover && this.rand(s, y, f, 14) > 0.08;
                    if (patch) {
                        tatter = this.rand(s, y, f, 15) < 0.45 ? 1 + (int)(this.rand(s, y, f, 16) * 5) : 0;
                    }

                    if (patch || tatter-- > 0) {
                        this.set(cell[0], y, cell[1], NET, 0);
                    }
                }
            }
        }
    }

    /** The blue debris chute with its red lengths, and the yellow mast of the goods hoist. */
    private void chuteAndHoist() {
        int u = 27;
        int w = RECESS - 3;
        int top = slab(13) + 1;
        for (int y = 1; y <= top; y++) {
            boolean red = y >= 13 && y <= 17 || y >= 40 && y <= 42;
            this.set(u, y, w, WOOL, red ? 14 : 11);
        }

        this.set(u, top + 1, w, WOOL, 11);
        this.set(u, top + 1, w + 1, WOOL, 11);
        this.set(u, 0, w, Tile.gravel.id);
        this.set(u - 1, 0, w, Tile.gravel.id);
        this.set(u, 0, w - 1, Tile.gravel.id);
        this.set(u + 1, 0, w - 1, Tile.gravel.id);

        for (int y = 0; y <= ROOF + 4; y++) {
            this.set(7, y, NORTH - 1, TUBE, 1);
            this.set(8, y, NORTH - 1, TUBE, 1);
        }
    }

    /** Blue mesh panels along the street, white sheet fencing with tags elsewhere; a gap someone made in the south fence. */
    private void fences() {
        int fu0 = SITE_U0 + 1;
        int fu1 = SITE_U1 - 1;
        int fw0 = SITE_W0 + 1;
        int fw1 = SITE_W1;
        for (int u = fu0; u <= fu1; u++) {
            for (int y = 0; y <= 1; y++) {
                this.set(u, y, fw0, Math.floorMod(u, 3) == 0 ? TUBE : NET, Math.floorMod(u, 3) == 0 ? 0 : 1);
                if (!(u >= 18 && u <= 19)) {
                    this.panel(u, y, fw1);
                }
            }
        }

        for (int w = fw0 + 1; w <= fw1; w++) {
            for (int y = 0; y <= 1; y++) {
                this.panel(fu0, y, w);
                this.panel(fu1, y, w);
            }
        }
    }

    private void panel(int u, int y, int w) {
        double r = this.rand(u, y, w, 15);
        this.set(u, y, w, WOOL, r < 0.12 ? GRAFFITI[(int)(this.rand(u, y, w, 16) * GRAFFITI.length)] : 0);
    }

    /** Site cabins, a container, the little pavilion, pallets and the crane truck left to rust. */
    private void yardProps() {
        this.cabin(15, -9, 25, -7, 0, 8);
        this.cabin(-4, -8, 1, -6, 0, 0);
        this.cabin(54, -10, 59, -8, 11, 11);
        // the pavilion by the north-east corner, over the ramp down to the car park
        for (int u = 61; u <= 65; u++) {
            for (int w = -9; w <= -3; w++) {
                boolean rim = u == 61 || u == 65 || w == -9 || w == -3;
                for (int y = 0; y <= 3; y++) {
                    this.set(u, y, w, rim ? RED : AIR);
                }

                this.set(u, 4, w, CONCRETE);
            }
        }

        for (int y = 0; y <= 2; y++) {
            this.set(63, y, -9, AIR);
        }

        this.set(61, 2, -6, GLASS);
        this.set(65, 2, -6, AIR);
        // pallets, some stacked, a pallet of bricks, sand and gravel heaps
        int[][] pallets = {{28, -6}, {29, -6}, {33, -7}, {34, -7}, {33, -6}, {-6, 25}, {-5, 25}, {10, -10}, {37, -9}, {38, -9}};
        for (int[] p : pallets) {
            this.set(p[0], 0, p[1], SLAB, WOOD_SLAB_DATA);
            if (this.rand(p[0], 0, p[1], 17) < 0.4) {
                this.set(p[0], 1, p[1], SLAB, WOOD_SLAB_DATA);
                this.set(p[0], 0, p[1], PLANKS);
            }
        }

        this.fill(37, 1, -9, 38, 2, -9, CREAM, 0);
        int[][] heaps = {{-6, -2, 12}, {50, 25, 13}, {12, 25, 13}};
        for (int[] h : heaps) {
            int id = h[2] == 12 ? Tile.sand.id : Tile.gravel.id;
            this.fill(h[0] - 1, 0, h[1] - 1, h[0] + 1, 0, h[1] + 1, id, 0);
            this.set(h[0], 1, h[1], id);
        }

        this.craneTruck(42, -11);
    }

    /** A site cabin: wall colour, roof colour, windows on the street side and a door on the other. */
    private void cabin(int u0, int w0, int u1, int w1, int wall, int roof) {
        for (int u = u0; u <= u1; u++) {
            for (int w = w0; w <= w1; w++) {
                boolean rim = u == u0 || u == u1 || w == w0 || w == w1;
                for (int y = 0; y <= 2; y++) {
                    this.set(u, y, w, rim ? WOOL : AIR, rim ? wall : 0);
                }

                this.set(u, 3, w, WOOL, roof);
            }
        }

        for (int u = u0 + 1; u < u1; u += 3) {
            this.set(u, 1, w0, GLASS);
        }

        this.set(u1 - 1, 0, w1, AIR);
        this.set(u1 - 1, 1, w1, AIR);
        for (int u = u0; u <= u1; u++) {
            if (this.rand(u, 1, w0, 18) < 0.25) {
                this.set(u, 0, w0, WOOL, GRAFFITI[(int)(this.rand(u, 0, w0, 19) * GRAFFITI.length)]);
            }
        }
    }

    /** The truck crane: rusty yellow cab and superstructure, the boom laid along it, black wheels, tags on it. */
    private void craneTruck(int u0, int w0) {
        int w = w0 + 1;
        for (int u = u0; u <= u0 + 8; u++) {
            this.set(u, 1, w, WOOL, 15);
            for (int dw = -1; dw <= 1; dw++) {
                this.set(u, 2, w + dw, u >= u0 + 7 ? WOOL : SLAB, u >= u0 + 7 ? 4 : 0);
            }
        }

        for (int u : new int[]{u0 + 1, u0 + 3, u0 + 7}) {
            this.set(u, 0, w - 1, WOOL, 15);
            this.set(u, 0, w + 1, WOOL, 15);
        }

        // the cab at the front, windscreen facing on
        for (int dw = -1; dw <= 1; dw++) {
            for (int y = 2; y <= 3; y++) {
                this.set(u0 + 7, y, w + dw, WOOL, 4);
                this.set(u0 + 8, y, w + dw, y == 3 ? GLASS : WOOL, y == 3 ? 0 : 4);
            }

            this.set(u0 + 7, 4, w + dw, WOOL, 4);
            this.set(u0 + 8, 4, w + dw, WOOL, 4);
        }

        this.set(u0 + 7, 3, w - 1, GLASS);
        this.set(u0 + 7, 3, w + 1, GLASS);
        // the turntable and operator's cabin
        for (int u = u0 + 2; u <= u0 + 4; u++) {
            for (int dw = -1; dw <= 1; dw++) {
                this.set(u, 3, w + dw, WOOL, 4);
            }
        }

        this.set(u0 + 4, 4, w + 1, GLASS);
        this.set(u0 + 4, 5, w + 1, WOOL, 4);
        // the boom, resting on its frame over the cab
        for (int u = u0 + 1; u <= u0 + 9; u++) {
            this.set(u, u >= u0 + 5 ? 5 : 4, w, WOOL, 4);
        }

        // rust and tags
        for (int u = u0; u <= u0 + 9; u++) {
            for (int y = 1; y <= 5; y++) {
                for (int dw = -1; dw <= 1; dw++) {
                    if (this.level.getTile(this.worldX(u, w + dw), this.oy + y, this.worldZ(u, w + dw)) == WOOL && this.inClip(u, w + dw)) {
                        double r = this.rand(u, y, w + dw, 20);
                        if (r < 0.18) {
                            this.set(u, y, w + dw, WOOL, r < 0.1 ? 1 : 12);
                        } else if (r < 0.26) {
                            this.set(u, y, w + dw, WOOL, GRAFFITI[(int)(this.rand(u, y, w + dw, 21) * GRAFFITI.length)]);
                        }
                    }
                }
            }
        }
    }

    /** Birches and other trees round the edges, still bare-ish in spring, bushes along the fences, grass everywhere else. */
    private void vegetation() {
        for (int[] t : TREES) {
            this.tree(t[0], t[1], t[2], t[3]);
        }

        for (int u = SITE_U0 + 2; u <= SITE_U1 - 2; u++) {
            for (int w = SITE_W0 + 2; w <= SITE_W1 - 1; w++) {
                if (this.dist(u, w) < 5 || u >= 26 && u <= 31 && w < 0 || !this.inClip(u, w)) {
                    continue;
                }

                if (this.level.getTile(this.worldX(u, w), this.oy, this.worldZ(u, w)) != 0) {
                    continue;
                }

                int ground = this.level.getTile(this.worldX(u, w), this.oy - 1, this.worldZ(u, w));
                if (ground != Tile.grass.id) {
                    continue;
                }

                double r = this.rand(u, 0, w, 22);
                boolean nearFence = u <= SITE_U0 + 4 || u >= SITE_U1 - 4 || w <= SITE_W0 + 4 || w >= SITE_W1 - 3;
                if (r < (nearFence ? 0.10 : 0.025)) {
                    this.set(u, 0, w, Tile.leaves.id, 0);
                    if (this.rand(u, 1, w, 23) < 0.4) {
                        this.set(u, 1, w, Tile.leaves.id, 0);
                    }
                } else if (r < 0.40) {
                    this.set(u, 0, w, Tile.tallgrass.id, 1);
                } else if (r < 0.41) {
                    this.set(u, 0, w, Tile.flower.id);
                }
            }
        }
    }

    private void tree(int u, int w, int height, int kind) {
        int crown = kind == 2 ? 2 : 3;
        int trunkTop = height - 2;
        for (int y = 0; y <= trunkTop; y++) {
            this.set(u, y, w, Tile.treeTrunk.id, kind);
        }

        for (int y = trunkTop - crown - 1; y <= height; y++) {
            int r = y >= height - 1 ? crown - 1 : crown;
            for (int du = -r; du <= r; du++) {
                for (int dw = -r; dw <= r; dw++) {
                    if (du == 0 && dw == 0 && y <= trunkTop) {
                        continue;
                    }

                    if (du * du + dw * dw > r * r + 1 || this.rand(u + du, y, w + dw, 24) > 0.4) {
                        continue;
                    }

                    this.set(u + du, y, w + dw, Tile.leaves.id, kind);
                }
            }
        }
    }
}
