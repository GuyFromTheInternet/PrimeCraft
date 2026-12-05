package net.minecraft.client.renderer.terrain;

import java.util.Arrays;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.level.tile.Tile;

/**
 * Which faces of a section can be seen from which through it: the pairs of its six faces that some region of its blocks
 * that do not block the view (anything but solid blocks: whole opaque cubes) touches both of. A line of sight through
 * the section passes through such blocks only, one face of each to the next, so it enters and leaves through faces of
 * one region; where no region touches two faces, nothing can be seen through from one to the other. The terrain's
 * occlusion culling ({@link TerrainRenderer#cull}) goes through sections only where they connect so.
 *
 * <p>The faces, as the game numbers them: 0 down (-y), 1 up (+y), 2 north (-z), 3 south (+z), 4 west (-x), 5 east (+x);
 * each face's opposite is its number with the lowest bit flipped. The result has bit {@code from * 6 + to} set where
 * {@code from} and {@code to} connect (both ways).
 *
 * <p>One instance is used by one thread at a time.
 */
public final class SectionVisibility {
    public static final int FACES = 6;
    /** Every face connected to every other: what is assumed of a section whose blocks are not known. */
    public static final long ALL = (1L << FACES * FACES) - 1L;
    /**
     * A wall between two faces takes a whole layer of the section (256 blocks); with fewer solid blocks than that every
     * face sees every other.
     */
    private static final int WALL = 256;

    private final boolean[] solid = new boolean[4096];
    private final boolean[] seen = new boolean[4096];
    private final int[] stack = new int[4096];

    /** The cell of block x, y, z within the section (each 0 to 15). */
    static int cell(int x, int y, int z) {
        return y << 8 | z << 4 | x;
    }

    /** Whether a block blocks the view: a whole opaque cube, as the mesher tells solid blocks (QuadSlicer). */
    static boolean blocksView(Tile tile) {
        return tile != null && SectionMesher.isSolidCube(tile);
    }

    /**
     * Works out the section at x0, y0, z0 (its least corner, in blocks) of a world, its blocks told apart by the tiles
     * given (by id: the builder's copies).
     */
    public long compute(LevelSource level, Tile[] tiles, int x0, int y0, int z0) {
        int count = 0;
        for (int y = 0; y < 16; y++) {
            for (int z = 0; z < 16; z++) {
                for (int x = 0; x < 16; x++) {
                    int id = level.getTile(x0 + x, y0 + y, z0 + z);
                    boolean blocks = id > 0 && blocksView(tiles[id]);
                    this.solid[cell(x, y, z)] = blocks;
                    if (blocks) {
                        count++;
                    }
                }
            }
        }

        return this.resolve(count);
    }

    /** The same, from which cells block the view (by {@link #cell}): for tests. */
    public long compute(boolean[] blocking) {
        int count = 0;
        for (int i = 0; i < 4096; i++) {
            this.solid[i] = blocking[i];
            if (blocking[i]) {
                count++;
            }
        }

        return this.resolve(count);
    }

    private long resolve(int count) {
        if (count < WALL) {
            return ALL;
        }

        if (count == 4096) {
            return 0L;
        }

        Arrays.fill(this.seen, false);
        long connected = 0L;
        for (int i = 0; i < 4096; i++) {
            if (!this.solid[i] && !this.seen[i] && faces(i) != 0) {
                int faces = this.flood(i);
                for (int a = 0; a < FACES; a++) {
                    if ((faces >> a & 1) != 0) {
                        for (int b = 0; b < FACES; b++) {
                            if ((faces >> b & 1) != 0) {
                                connected |= 1L << a * FACES + b;
                            }
                        }
                    }
                }
            }
        }

        return connected;
    }

    /** The faces a cell lies on, as bits. */
    private static int faces(int i) {
        int x = i & 15;
        int z = i >> 4 & 15;
        int y = i >> 8;
        int faces = 0;
        if (y == 0) {
            faces |= 1;
        } else if (y == 15) {
            faces |= 2;
        }

        if (z == 0) {
            faces |= 4;
        } else if (z == 15) {
            faces |= 8;
        }

        if (x == 0) {
            faces |= 16;
        } else if (x == 15) {
            faces |= 32;
        }

        return faces;
    }

    /** Fills the region of cells not blocking the view from cell start; returns the faces it touches. */
    private int flood(int start) {
        int top = 0;
        this.stack[top++] = start;
        this.seen[start] = true;
        int faces = 0;
        while (top > 0) {
            int i = this.stack[--top];
            faces |= faces(i);
            int x = i & 15;
            int z = i >> 4 & 15;
            int y = i >> 8;
            if (x > 0) {
                top = this.push(i - 1, top);
            }

            if (x < 15) {
                top = this.push(i + 1, top);
            }

            if (z > 0) {
                top = this.push(i - 16, top);
            }

            if (z < 15) {
                top = this.push(i + 16, top);
            }

            if (y > 0) {
                top = this.push(i - 256, top);
            }

            if (y < 15) {
                top = this.push(i + 256, top);
            }
        }

        return faces;
    }

    private int push(int i, int top) {
        if (!this.solid[i] && !this.seen[i]) {
            this.seen[i] = true;
            this.stack[top++] = i;
        }

        return top;
    }

    /** The faces a line of sight entering through any of the faces given (bits) can leave by. */
    public static int exits(long visibility, int entries) {
        int exits = 0;
        for (int from = 0; from < FACES; from++) {
            if ((entries >> from & 1) != 0) {
                exits |= (int)(visibility >>> from * FACES) & (1 << FACES) - 1;
            }
        }

        return exits;
    }
}
