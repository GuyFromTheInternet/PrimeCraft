package net.minecraft.client.renderer;

import java.util.Arrays;
import java.util.List;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.item.FallingTile;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LightColor;
import net.minecraft.world.level.LightLayer;
import net.minecraft.world.level.tile.Tile;
import util.Mth;

/**
 * The light round the falling blocks (sand, gravel), worked out each frame as the game's light engine would have it with
 * every falling block a block where it is drawn, so that the world round them is lit as round blocks there, every step
 * of the way down: sky light and block light, the moving lights (see {@link LightVolume}) and the shade of the corners
 * round them.
 *
 * <p>A falling block is mostly in two places at once, the place its bottom is in and the one above. Its light is the
 * light with it in the lower place and with it in the upper, blended by how much of it is in each: as it falls, the
 * light it leaves goes smoothly from place to place, and wherever it is, it is the light of a block in one place or the
 * other. Falling blocks near enough to each other to shade the same places are worked out together: the blend is over
 * the light with each in its upper place while the share of it there is more than a mark and in its lower place after,
 * as the mark goes from 0 to 1, so each moves over by itself as it falls.
 *
 * <p>With the falling blocks put in places, the light is worked out as the light engine works it out when blocks are put
 * down (see {@code LightUpdate}): the sky light no longer comes straight down the columns under them, the light that
 * came to any place through them is taken away, and the places it was taken from are lit again from round them.
 */
final class FallingLight {
    private static final int HEIGHT = LightVolume.HEIGHT;
    private static final int CLOSED = 15;
    /** How far apart falling blocks may be, along x or z, and still be worked out together. */
    private static final int CLUSTER_REACH = 32;
    /** The most falling blocks worked out in a frame, the nearest the camera. */
    private static final int MAX_BLOCKS = 256;
    /** The most marks a cluster's blend is worked out at: beyond, shares are taken to sixteenths. */
    private static final int MAX_MARKS = 16;
    /** The most places a falling block's light may be taken away from, in each light. */
    private static final int MAX_REGION = 1 << 15;
    /** The most places looked at in a frame. */
    private static final int MAX_PLACES = 1 << 18;
    private static final int[] SIDE_X = {-1, 1, 0, 0, 0, 0};
    private static final int[] SIDE_Y = {0, 0, -1, 1, 0, 0};
    private static final int[] SIDE_Z = {0, 0, 0, 0, -1, 1};
    /** The face of the neighbour on each side that looks back this way, as LightUpdate numbers faces. */
    private static final int[] FACING_BACK = {5, 4, 1, 0, 3, 2};

    private Level level;
    private boolean sky;

    // The falling blocks this frame: the lower of the two places each is in, how much of it is in the upper one, and
    // the cluster it is worked out in.
    private int blockCount;
    private int[] blockX = new int[16];
    private int[] blockY = new int[16];
    private int[] blockZ = new int[16];
    private float[] blockShare = new float[16];
    private double[] blockDistance = new double[16];
    private int[] blockCluster = new int[16];
    private int[] members = new int[16];

    // The places looked at this frame: a table of their indexes by their cell in the light volume, and for each its place
    // in the world, its block, what that takes of the light (LightVolume.COST), the block light it gives off by itself,
    // whether the sky light comes straight down to it, and the world's sky light and block light in it.
    private int[] table = new int[1 << 12];
    private int count;
    private int[] keys = new int[1024];
    private int[] xs = new int[1024];
    private int[] ys = new int[1024];
    private int[] zs = new int[1024];
    private int[] tiles = new int[1024];
    private byte[] costs = new byte[1024];
    private byte[] emits = new byte[1024];
    private boolean[] skyLit = new boolean[1024];
    private byte[] worldSky = new byte[1024];
    private byte[] worldBlock = new byte[1024];

    // Each blend's: the places the falling blocks are in, those under them the sky no longer comes straight down to, the
    // places whose light was taken away and given back in each light and the light they have again, and which were
    // added to their cluster's sums.
    private int blend;
    private int[] closedAt = new int[1024];
    private int[] unlitAt = new int[1024];
    private int[] skyAt = new int[1024];
    private int[] blockAt = new int[1024];
    private int[] countedAt = new int[1024];
    private byte[] skyLight = new byte[1024];
    private byte[] blockLight = new byte[1024];
    private int[] closed = new int[64];
    private int closedCount;
    private int[] skyRegion = new int[256];
    private int skyRegionCount;
    private int[] blockRegion = new int[256];
    private int blockRegionCount;
    private final int[][] bucket = new int[16][];
    private final int[] bucketCount = new int[16];

    // Each cluster's sums over its blends, for each place in any of them: the weight of the blends it was in, of those it
    // was open in, and its sky light and block light times weight.
    private int cluster;
    private int[] clusterAt = new int[1024];
    private float[] seen = new float[1024];
    private float[] open = new float[1024];
    private float[] sumSky = new float[1024];
    private float[] sumBlock = new float[1024];
    private int[] clusterPlaces = new int[256];
    private int clusterPlaceCount;

    // This frame's light, for each place the falling blocks change it in: how much less sky light and block light it has,
    // the share of it they leave open taken in (for the shaders, which blend it with the places round it), how much less
    // the part they leave open has (for the falling blocks themselves) and how much of it they fill.
    private int frame;
    private int[] resultAt = new int[1024];
    private float[] dropSky = new float[1024];
    private float[] dropBlock = new float[1024];
    private float[] dimSky = new float[1024];
    private float[] dimBlock = new float[1024];
    private float[] fill = new float[1024];
    private int[] results = new int[256];
    private int resultCount;
    private int lastResultCount;

    FallingLight() {
        for (int v = 0; v < 16; v++) {
            this.bucket[v] = new int[64];
        }
    }

    /**
     * Works out the light round the falling blocks drawn this frame, a partial tick a on, within {@code reach} blocks of
     * the camera at x, z along x and z.
     */
    void update(Level level, boolean sky, double camX, double camZ, float a, double reach) {
        this.level = level;
        this.sky = sky;
        this.frame++;
        this.lastResultCount = this.resultCount;
        this.resultCount = 0;
        if (this.count > 0) {
            Arrays.fill(this.table, 0);
            this.count = 0;
        }

        this.collect(level, camX, camZ, a, reach);
        if (this.blockCount == 0) {
            return;
        }

        int clusters = this.cluster();
        for (int c = 0; c < clusters; c++) {
            int n = 0;
            for (int i = 0; i < this.blockCount; i++) {
                if (this.blockCluster[i] == c) {
                    this.members[n++] = i;
                }
            }

            this.solveCluster(n);
        }
    }

    /** Whether the falling blocks change the light this frame or did last frame: what they change is to be sent again. */
    boolean changed() {
        return this.resultCount > 0 || this.lastResultCount > 0;
    }

    /** How many places the falling blocks change the light in this frame. */
    int resultCount() {
        return this.resultCount;
    }

    /** The cell in the light volume of the i-th place the light is changed in. */
    int resultCell(int i) {
        return this.keys[this.results[i]];
    }

    /**
     * What the falling blocks do to the i-th place, for the shaders, as the bytes of a texel: how much less sky light and
     * block light it has, the share of it they leave open taken in (17 a level), and how much of it they fill (out of 255).
     */
    int resultTexel(int i) {
        int p = this.results[i];
        int sky = Math.min(Math.max(Math.round(this.dropSky[p] * 17.0F), 0), 255);
        int block = Math.min(Math.max(Math.round(this.dropBlock[p] * 17.0F), 0), 255);
        int filled = Math.min(Math.max(Math.round(this.fill[p] * 255.0F), 0), 255);
        return sky | block << 8 | filled << 16;
    }

    /** How much of the cell in the light volume the falling blocks leave open, out of 256: for the moving lights. */
    int openShare(int cell) {
        if (this.resultCount == 0) {
            return 256;
        }

        int p = this.indexOf(cell);
        return p < 0 || this.resultAt[p] != this.frame ? 256 : 256 - Math.round(Math.min(this.fill[p], 1.0F) * 256.0F);
    }

    /**
     * The light at x, y, z, given as the world has it, in the part of the place the falling blocks leave open, with them
     * as blocks where they are: for a falling block to be lit as the block it was and will be is.
     */
    int lightAt(int x, int y, int z, int light) {
        if (this.resultCount == 0 || y < 0 || y >= HEIGHT) {
            return light;
        }

        int p = this.find(x, y, z);
        if (p < 0 || this.resultAt[p] != this.frame) {
            return light;
        }

        return LightColor.less(light, Math.round(this.dimSky[p] * 16.0F), Math.round(this.dimBlock[p] * 16.0F));
    }

    // ---------------------------------------------------------------- the falling blocks

    private void collect(Level level, double camX, double camZ, float a, double reach) {
        this.blockCount = 0;
        List<Entity> entities = level.getAllEntities();
        for (int i = 0; i < entities.size(); i++) {
            Entity e = entities.get(i);
            if (!(e instanceof FallingTile) || e.removed) {
                continue;
            }

            // Its least corner, where it is drawn.
            double x = e.xOld + (e.x - e.xOld) * a - 0.5;
            double y = e.yOld + (e.y - e.yOld) * a - 0.5;
            double z = e.zOld + (e.z - e.zOld) * a - 0.5;
            double dx = Math.abs(x + 0.5 - camX);
            double dz = Math.abs(z + 0.5 - camZ);
            if (dx > reach || dz > reach) {
                continue;
            }

            int by = Mth.floor(y);
            if (by < -1 || by >= HEIGHT) {
                continue;
            }

            if (this.blockCount == this.blockX.length) {
                int length = this.blockCount * 2;
                this.blockX = Arrays.copyOf(this.blockX, length);
                this.blockY = Arrays.copyOf(this.blockY, length);
                this.blockZ = Arrays.copyOf(this.blockZ, length);
                this.blockShare = Arrays.copyOf(this.blockShare, length);
                this.blockDistance = Arrays.copyOf(this.blockDistance, length);
                this.blockCluster = Arrays.copyOf(this.blockCluster, length);
                this.members = Arrays.copyOf(this.members, length);
            }

            int b = this.blockCount++;
            // Falling blocks fall straight down, in the middle of their column.
            this.blockX[b] = Mth.floor(x + 0.5);
            this.blockY[b] = by;
            this.blockZ[b] = Mth.floor(z + 0.5);
            this.blockShare[b] = (float)(y - by);
            this.blockDistance[b] = Math.max(dx, dz);
        }

        if (this.blockCount > MAX_BLOCKS) {
            // Only the nearest: sort them by how far off they are, a few hundred at most.
            Integer[] order = new Integer[this.blockCount];
            for (int i = 0; i < this.blockCount; i++) {
                order[i] = i;
            }

            Arrays.sort(order, (p, q) -> Double.compare(this.blockDistance[p], this.blockDistance[q]));
            int[] x = new int[MAX_BLOCKS];
            int[] y = new int[MAX_BLOCKS];
            int[] z = new int[MAX_BLOCKS];
            float[] share = new float[MAX_BLOCKS];
            for (int i = 0; i < MAX_BLOCKS; i++) {
                x[i] = this.blockX[order[i]];
                y[i] = this.blockY[order[i]];
                z[i] = this.blockZ[order[i]];
                share[i] = this.blockShare[order[i]];
            }

            System.arraycopy(x, 0, this.blockX, 0, MAX_BLOCKS);
            System.arraycopy(y, 0, this.blockY, 0, MAX_BLOCKS);
            System.arraycopy(z, 0, this.blockZ, 0, MAX_BLOCKS);
            System.arraycopy(share, 0, this.blockShare, 0, MAX_BLOCKS);
            this.blockCount = MAX_BLOCKS;
        }
    }

    /** Puts falling blocks near enough to shade the same places in the same cluster; returns how many clusters there are. */
    private int cluster() {
        int[] parent = this.blockCluster;
        for (int i = 0; i < this.blockCount; i++) {
            parent[i] = i;
        }

        for (int i = 0; i < this.blockCount; i++) {
            for (int j = i + 1; j < this.blockCount; j++) {
                if (Math.abs(this.blockX[i] - this.blockX[j]) <= CLUSTER_REACH && Math.abs(this.blockZ[i] - this.blockZ[j]) <= CLUSTER_REACH) {
                    int ri = root(parent, i);
                    int rj = root(parent, j);
                    if (ri != rj) {
                        parent[Math.max(ri, rj)] = Math.min(ri, rj);
                    }
                }
            }
        }

        // Number the clusters by their roots, which come first.
        int clusters = 0;
        for (int i = 0; i < this.blockCount; i++) {
            int r = root(parent, i);
            parent[i] = r == i ? -1 - clusters++ : parent[r];
        }

        for (int i = 0; i < this.blockCount; i++) {
            parent[i] = -1 - parent[i];
        }

        return clusters;
    }

    private static int root(int[] parent, int i) {
        // Roots are numbered (negative) once their whole cluster is joined, which happens only after every join.
        while (parent[i] >= 0 && parent[i] != i) {
            i = parent[i];
        }

        return i;
    }

    /** Works out the light round the falling blocks in members[0..n) together. */
    private void solveCluster(int n) {
        // The shares in their upper places, each where a block moves over: sorted, each once.
        float[] marks = new float[n];
        int markCount = this.marks(n, marks, 256.0F);
        if (markCount > MAX_MARKS) {
            markCount = this.marks(n, marks, 16.0F);
        }

        this.cluster++;
        this.clusterPlaceCount = 0;
        float from = 0.0F;
        for (int k = 0; k <= markCount; k++) {
            float to = k < markCount ? marks[k] : 1.0F;
            if (to - from > 1.0E-4F) {
                // While the mark goes from 'from' to 'to', the blocks with more than that in their upper places are there.
                this.solveBlend(n, to, to - from);
            }

            from = to;
        }

        this.fold();
    }

    /** The members' shares in their upper places, rounded to 1/steps (between 0 and 1, not either), sorted, each once. */
    private int marks(int n, float[] marks, float steps) {
        int count = 0;
        for (int i = 0; i < n; i++) {
            int b = this.members[i];
            float share = Math.round(this.blockShare[b] * steps) / steps;
            this.blockShare[b] = share;
            if (share > 0.0F && share < 1.0F) {
                marks[count++] = share;
            }
        }

        Arrays.sort(marks, 0, count);
        int distinct = 0;
        for (int i = 0; i < count; i++) {
            if (distinct == 0 || marks[i] > marks[distinct - 1]) {
                marks[distinct++] = marks[i];
            }
        }

        return distinct;
    }

    /**
     * Works out the light with each of the members in its upper place if its share there is at least {@code upper}, and
     * in its lower place otherwise, and adds it to the cluster's sums, by {@code weight}.
     */
    private void solveBlend(int n, float upper, float weight) {
        int b = ++this.blend;
        this.closedCount = 0;
        this.skyRegionCount = 0;
        this.blockRegionCount = 0;
        for (int i = 0; i < n; i++) {
            int m = this.members[i];
            int y = this.blockY[m] + (this.blockShare[m] >= upper ? 1 : 0);
            if (y < 0 || y >= HEIGHT) {
                continue;
            }

            int p = this.place(this.blockX[m], y, this.blockZ[m]);
            // Not in a place that is closed already, nor one with a light in it (a torch it falls past): it shines on.
            if (p < 0 || this.costs[p] == CLOSED || this.emits[p] > 0 || this.closedAt[p] == b) {
                continue;
            }

            this.closedAt[p] = b;
            this.closed = push(this.closed, this.closedCount++, p);
            this.blockAt[p] = b;
            this.blockRegion = push(this.blockRegion, this.blockRegionCount++, p);
            if (this.sky) {
                this.skyAt[p] = b;
                this.skyRegion = push(this.skyRegion, this.skyRegionCount++, p);
            }
        }

        if (this.sky) {
            // Under each, the sky light no longer comes straight down, as far down as it did.
            for (int i = 0; i < this.closedCount; i++) {
                int p = this.closed[i];
                if (!this.skyLit[p]) {
                    continue;
                }

                for (int y = this.ys[p] - 1; y >= 0; y--) {
                    int q = this.place(this.xs[p], y, this.zs[p]);
                    if (q < 0 || !this.skyLit[q] || this.unlitAt[q] == b) {
                        break;
                    }

                    if (this.closedAt[q] == b) {
                        continue;
                    }

                    this.unlitAt[q] = b;
                    this.skyAt[q] = b;
                    this.skyRegion = push(this.skyRegion, this.skyRegionCount++, q);
                }
            }

            this.skyRegionCount = this.relight(true, this.skyRegionCount);
        }

        this.blockRegionCount = this.relight(false, this.blockRegionCount);

        // Add this light to the cluster's sums, for every place it took light from or filled.
        this.count(this.closed, this.closedCount, b, weight);
        this.count(this.skyRegion, this.skyRegionCount, b, weight);
        this.count(this.blockRegion, this.blockRegionCount, b, weight);
    }

    private void count(int[] places, int n, int b, float weight) {
        for (int i = 0; i < n; i++) {
            int p = places[i];
            if (this.countedAt[p] == b) {
                continue;
            }

            this.countedAt[p] = b;
            if (this.clusterAt[p] != this.cluster) {
                this.clusterAt[p] = this.cluster;
                this.seen[p] = 0.0F;
                this.open[p] = 0.0F;
                this.sumSky[p] = 0.0F;
                this.sumBlock[p] = 0.0F;
                this.clusterPlaces = push(this.clusterPlaces, this.clusterPlaceCount++, p);
            }

            this.seen[p] += weight;
            if (this.closedAt[p] != b) {
                this.open[p] += weight;
                this.sumSky[p] += weight * (this.skyAt[p] == b ? this.skyLight[p] : this.worldSky[p]);
                this.sumBlock[p] += weight * (this.blockAt[p] == b ? this.blockLight[p] : this.worldBlock[p]);
            }
        }
    }

    /**
     * Takes away the light that came through the places in the region so far (sky light, or block light), from every place
     * that has the light of one taken away from less what it takes, as far as that goes; then lights them all again from
     * what they give off themselves and from the places round them that kept their light, spreading from the brightest
     * down, as the light engine does. Returns how many places the region has.
     *
     * <p>The places' arrays grow as places are looked at, so they are read from the fields every time.
     */
    private int relight(boolean skyLayer, int size) {
        int b = this.blend;
        for (int head = 0; head < size; head++) {
            int m = skyLayer ? this.skyRegion[head] : this.blockRegion[head];
            int from = skyLayer ? this.worldSky[m] : this.worldBlock[m];
            for (int side = 0; side < 6; side++) {
                int ny = this.ys[m] + SIDE_Y[side];
                if (ny < 0 || ny >= HEIGHT) {
                    continue;
                }

                // Every place beside one in the region is looked at here, so the rest need only find them.
                int q = this.place(this.xs[m] + SIDE_X[side], ny, this.zs[m] + SIDE_Z[side]);
                if (q < 0 || this.costs[q] == CLOSED || this.closedAt[q] == b || this.inRegion(skyLayer, q)) {
                    continue;
                }

                int lq = skyLayer ? this.worldSky[q] : this.worldBlock[q];
                if (lq > 0 && lq == from - this.costs[q] && size < MAX_REGION) {
                    if (skyLayer) {
                        this.skyAt[q] = b;
                        this.skyRegion = push(this.skyRegion, size++, q);
                    } else {
                        this.blockAt[q] = b;
                        this.blockRegion = push(this.blockRegion, size++, q);
                    }
                }
            }
        }

        for (int i = 0; i < size; i++) {
            int p = skyLayer ? this.skyRegion[i] : this.blockRegion[i];
            int v = 0;
            if (this.closedAt[p] != b) {
                v = skyLayer ? (this.skyLit[p] && this.unlitAt[p] != b ? 15 : 0) : this.emits[p];
                for (int side = 0; side < 6; side++) {
                    int ny = this.ys[p] + SIDE_Y[side];
                    if (ny < 0 || ny >= HEIGHT) {
                        continue;
                    }

                    int q = this.find(this.xs[p] + SIDE_X[side], ny, this.zs[p] + SIDE_Z[side]);
                    if (q < 0 || this.closedAt[q] == b || this.inRegion(skyLayer, q)) {
                        continue;
                    }

                    v = Math.max(v, this.lightFrom(skyLayer, q, side) - this.costs[p]);
                }
            }

            v = Math.max(v, 0);
            this.setLight(skyLayer, p, v);
            if (v > 1) {
                this.queue(v, p);
            }
        }

        for (int v = 15; v > 1; v--) {
            int[] cells = this.bucket[v];
            for (int k = 0; k < this.bucketCount[v]; k++) {
                int p = cells[k];
                if (this.lightOf(skyLayer, p) != v) {
                    continue;
                }

                for (int side = 0; side < 6; side++) {
                    int ny = this.ys[p] + SIDE_Y[side];
                    if (ny < 0 || ny >= HEIGHT) {
                        continue;
                    }

                    int q = this.find(this.xs[p] + SIDE_X[side], ny, this.zs[p] + SIDE_Z[side]);
                    if (q < 0 || !this.inRegion(skyLayer, q) || this.closedAt[q] == b) {
                        continue;
                    }

                    // Spreading only ever goes to a lower level (every place takes at least one), never into this bucket.
                    int nv = v - this.costs[q];
                    if (nv > this.lightOf(skyLayer, q)) {
                        this.setLight(skyLayer, q, nv);
                        if (nv > 1) {
                            this.queue(nv, q);
                        }
                    }
                }
            }

            this.bucketCount[v] = 0;
        }

        // Never lighter than the world has it: blocks only take light away.
        for (int i = 0; i < size; i++) {
            int p = skyLayer ? this.skyRegion[i] : this.blockRegion[i];
            int world = skyLayer ? this.worldSky[p] : this.worldBlock[p];
            if (this.lightOf(skyLayer, p) > world) {
                this.setLight(skyLayer, p, world);
            }
        }

        return size;
    }

    private boolean inRegion(boolean skyLayer, int p) {
        return (skyLayer ? this.skyAt[p] : this.blockAt[p]) == this.blend;
    }

    private int lightOf(boolean skyLayer, int p) {
        return skyLayer ? this.skyLight[p] : this.blockLight[p];
    }

    private void setLight(boolean skyLayer, int p, int v) {
        if (skyLayer) {
            this.skyLight[p] = (byte)v;
        } else {
            this.blockLight[p] = (byte)v;
        }
    }

    private void queue(int v, int p) {
        int[] cells = this.bucket[v];
        if (this.bucketCount[v] == cells.length) {
            cells = this.bucket[v] = Arrays.copyOf(cells, cells.length * 2);
        }

        cells[this.bucketCount[v]++] = p;
    }

    /** The light that comes from the place q to the one beside it on the side given, as LightUpdate takes it. */
    private int lightFrom(boolean skyLayer, int q, int side) {
        if (skyLayer) {
            return this.worldSky[q];
        }

        int light = this.worldBlock[q];
        int tile = this.tiles[q];
        if (light < 15 && Tile.facedLight[tile]) {
            light = Math.max(light, Tile.tiles[tile].getGlow(this.level, this.xs[q], this.ys[q], this.zs[q], FACING_BACK[side]));
        }

        return light;
    }

    /** Adds the cluster's light to the frame's: what it changes in each place it was worked out in. */
    private void fold() {
        for (int i = 0; i < this.clusterPlaceCount; i++) {
            int p = this.clusterPlaces[i];
            // The blends it was not in, it kept the world's light in.
            float rest = 1.0F - this.seen[p];
            float wSky = this.worldSky[p];
            float wBlock = this.worldBlock[p];
            float openShare = this.open[p] + rest;
            float sky = this.sumSky[p] + rest * wSky;
            float block = this.sumBlock[p] + rest * wBlock;
            float openSky = openShare > 1.0E-3F ? sky / openShare : wSky;
            float openBlock = openShare > 1.0E-3F ? block / openShare : wBlock;
            if (this.resultAt[p] != this.frame) {
                this.resultAt[p] = this.frame;
                this.dropSky[p] = 0.0F;
                this.dropBlock[p] = 0.0F;
                this.dimSky[p] = 0.0F;
                this.dimBlock[p] = 0.0F;
                this.fill[p] = 0.0F;
                this.results = push(this.results, this.resultCount++, p);
            }

            this.dropSky[p] += wSky - sky;
            this.dropBlock[p] += wBlock - block;
            this.dimSky[p] += wSky - openSky;
            this.dimBlock[p] += wBlock - openBlock;
            this.fill[p] += 1.0F - openShare;
        }
    }

    // ---------------------------------------------------------------- the places looked at

    private static int hash(int key, int mask) {
        return key * 0x9E3779B9 >>> 7 & mask;
    }

    private int indexOf(int key) {
        int mask = this.table.length - 1;
        for (int h = hash(key, mask); ; h = h + 1 & mask) {
            int at = this.table[h];
            if (at == 0) {
                return -1;
            }

            if (this.keys[at - 1] == key) {
                return at - 1;
            }
        }
    }

    private int find(int x, int y, int z) {
        int key = LightVolume.cellOf(x, y, z);
        int mask = this.table.length - 1;
        for (int h = hash(key, mask); ; h = h + 1 & mask) {
            int at = this.table[h];
            if (at == 0) {
                return -1;
            }

            int i = at - 1;
            if (this.xs[i] == x && this.ys[i] == y && this.zs[i] == z) {
                return i;
            }
        }
    }

    /** The index of the place at x, y, z, which is looked at in the world the first time; -1 if too many are. */
    private int place(int x, int y, int z) {
        int key = LightVolume.cellOf(x, y, z);
        int mask = this.table.length - 1;
        int h = hash(key, mask);
        for (int at = this.table[h]; at != 0; at = this.table[h]) {
            int i = at - 1;
            if (this.xs[i] == x && this.ys[i] == y && this.zs[i] == z) {
                return i;
            }

            h = h + 1 & mask;
        }

        if (this.count >= MAX_PLACES) {
            return -1;
        }

        if (this.count == this.xs.length) {
            this.grow();
        }

        int i = this.count++;
        this.table[h] = i + 1;
        this.keys[i] = key;
        this.xs[i] = x;
        this.ys[i] = y;
        this.zs[i] = z;
        int id = this.level.getTile(x, y, z);
        this.tiles[i] = id;
        this.costs[i] = (byte)LightVolume.cost(id);
        this.emits[i] = (byte)Tile.ownEmission(id);
        this.skyLit[i] = this.sky && this.level.isSkyLit(x, y, z);
        this.worldSky[i] = (byte)(this.sky ? this.level.getBrightness(LightLayer.Sky, x, y, z) : 0);
        this.worldBlock[i] = (byte)this.level.getBrightness(LightLayer.Block, x, y, z);
        if (this.count * 2 > this.table.length) {
            this.rehash();
        }

        return i;
    }

    private void rehash() {
        int[] table = new int[this.table.length * 2];
        int mask = table.length - 1;
        for (int i = 0; i < this.count; i++) {
            int h = hash(this.keys[i], mask);
            while (table[h] != 0) {
                h = h + 1 & mask;
            }

            table[h] = i + 1;
        }

        this.table = table;
    }

    private void grow() {
        int length = this.xs.length * 2;
        this.keys = Arrays.copyOf(this.keys, length);
        this.xs = Arrays.copyOf(this.xs, length);
        this.ys = Arrays.copyOf(this.ys, length);
        this.zs = Arrays.copyOf(this.zs, length);
        this.tiles = Arrays.copyOf(this.tiles, length);
        this.costs = Arrays.copyOf(this.costs, length);
        this.emits = Arrays.copyOf(this.emits, length);
        this.skyLit = Arrays.copyOf(this.skyLit, length);
        this.worldSky = Arrays.copyOf(this.worldSky, length);
        this.worldBlock = Arrays.copyOf(this.worldBlock, length);
        this.closedAt = Arrays.copyOf(this.closedAt, length);
        this.unlitAt = Arrays.copyOf(this.unlitAt, length);
        this.skyAt = Arrays.copyOf(this.skyAt, length);
        this.blockAt = Arrays.copyOf(this.blockAt, length);
        this.countedAt = Arrays.copyOf(this.countedAt, length);
        this.skyLight = Arrays.copyOf(this.skyLight, length);
        this.blockLight = Arrays.copyOf(this.blockLight, length);
        this.clusterAt = Arrays.copyOf(this.clusterAt, length);
        this.seen = Arrays.copyOf(this.seen, length);
        this.open = Arrays.copyOf(this.open, length);
        this.sumSky = Arrays.copyOf(this.sumSky, length);
        this.sumBlock = Arrays.copyOf(this.sumBlock, length);
        this.resultAt = Arrays.copyOf(this.resultAt, length);
        this.dropSky = Arrays.copyOf(this.dropSky, length);
        this.dropBlock = Arrays.copyOf(this.dropBlock, length);
        this.dimSky = Arrays.copyOf(this.dimSky, length);
        this.dimBlock = Arrays.copyOf(this.dimBlock, length);
        this.fill = Arrays.copyOf(this.fill, length);
    }

    private static int[] push(int[] list, int at, int value) {
        if (at == list.length) {
            list = Arrays.copyOf(list, list.length * 2);
        }

        list[at] = value;
        return list;
    }
}
