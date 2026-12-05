package net.minecraft.client.renderer.terrain;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import net.minecraft.client.renderer.culling.Culler;
import net.minecraft.client.renderer.gpu.Matrix4f;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.client.renderer.tileentity.TileEntityRenderDispatcher;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.level.tile.entity.TileEntity;
import util.Mth;

/**
 * The world's blocks, drawn: a grid of sections round the camera, each built into meshes from a copy of the world on
 * threads of their own ({@link TerrainBuilder}), the meshes kept in one buffer on the graphics card
 * ({@link TerrainBuffer}), and each pass drawn with one call.
 *
 * <p>The view is the one the game always had: as many sections across as the view distance needs round the camera, and
 * the world's height. The grid holding them is {@link #MARGIN} sections wider on every side and wraps round as the
 * camera moves, each slot of it covering the one place of the grid's span that falls to it; the span moves only when
 * the view would leave it, and then only as far as it must. So the camera can go back and forth that far without a
 * section changing place; one that does is built anew there. Sections beyond the view keep their meshes for when it
 * comes back, but are not drawn, built or waited for.
 *
 * <p>What is built where and when:
 * <ul>
 * <li>a section within 16 blocks of the camera that changed, and one marked urgent (round a falling block), is built
 * at once on the game thread, before the frame is drawn, so what the player does shows in the very next frame, as it
 * always did;
 * <li>everything else is built on the builder threads, what is in view before what is not, nearest first; the copies of
 * the world they work from are taken on the game thread, a few milliseconds' worth a frame (taking one may load or
 * generate a chunk), and their meshes put on the card as they come back.
 * </ul>
 * A section keeps drawing its old meshes until new ones arrive.
 *
 * <p>Everything here runs on the game thread, but the builders' own work.
 */
public final class TerrainRenderer {
    /** How long a frame may spend copying the world for the builders, in nanoseconds; at least one copy is always taken. */
    private static final long CAPTURE_BUDGET = 2000000L;
    /** How many finished builds a frame puts on the card at most. */
    private static final int UPLOADS_PER_FRAME = 96;
    /** A changed section whose middle is this close to the camera (squared, in blocks) is built at once: 16 blocks. */
    private static final float NEAR = 256.0F;
    /** Sections built, counted for the frames-per-second line. */
    public static int updates;
    /** How many sections the grid keeps beyond the view on every side. */
    static final int MARGIN = 2;
    /**
     * How many vertices of solid blocks to make room for, for each section of the view, when a grid is made: a view of
     * forest and hills, measured, needs some 1530 a section (and water little), most views less. More is made as needed.
     */
    private static final long SOLID_VERTICES_PER_SECTION = 1536L;
    private static final long WATER_VERTICES_PER_SECTION = 64L;
    /**
     * Whether the world's pass, and the shadow map's, leave out the groups of faces that cannot show in them
     * ({@link QuadSlicer}); off, they draw every face, for tests that the pictures are the same either way.
     */
    public static boolean faceCulling = true;
    public static boolean shadowCulling = true;
    /**
     * Whether the world's pass leaves out the sections that nothing can be seen of from the eye: those no line of sight
     * reaches through the sections between (see {@link #cull}). Off, it goes by the frustum alone, for tests that the
     * pictures are the same either way.
     *
     * <p>The pictures are the same only because blocks are whole where they meet: the atlas pads every block's picture
     * with its own edge, so the texture read just off it at an edge is the block's own colour, not a clear texel the alpha
     * test would let the rock behind show through (tools/harness/suites/occlusion.txt checks it).
     */
    public static boolean occlusionCulling = true;
    // The occlusion search: the count of searches made (each section remembers the last it was reached in), the sections
    // of the layer being gone through and of the next, and where the eye is from the camera.
    private int searches;
    private TerrainSection[] layer = new TerrainSection[512];
    private TerrainSection[] nextLayer = new TerrainSection[512];
    private final float[] eyeOffset = new float[4];
    /** Sections the last occlusion search reached, for the debug screen. */
    private int reachedSections;
    // The way each face looks, as sections: down, up, north, south, west, east.
    private static final int[] FACE_X = {0, 0, 0, 0, -1, 1};
    private static final int[] FACE_Y = {-1, 1, 0, 0, 0, 0};
    private static final int[] FACE_Z = {0, 0, -1, 1, 0, 0};
    private static final int ALL_FACES = (1 << SectionVisibility.FACES) - 1;
    /**
     * Whether the shadow map's pass keeps the faces edge on to the light (the sun goes over in the y-z plane, so those
     * facing along x). They cover nothing but for slivers that the rounding of the map's matrix and the card's snapping
     * of corners to its grid make of some: a texel here and there along an edge. Few as they are, the shadows' variance
     * makes a wedge of light of one at the foot of a cliff, so leaving them out changes the shadows a little, and saves
     * only some 0.03 ms a frame (the card throws away triangles with no area cheaply). Kept, the pass draws the very same
     * map as with every face, which the tests check to the bit.
     */
    public static boolean shadowEdgeOn = true;
    /**
     * How far behind the plane of a group's nearest face the eye must be for the group to be left out, in blocks: a
     * margin for rounding, far wider than it needs to be and far narrower than a block.
     */
    private static final float BEHIND = 1.0F / 64.0F;

    private final List<TileEntity> globalTileEntities;
    private Level level;
    private BiomeCache biomes;
    private TerrainBuffer buffer;
    private final TerrainBuilder builder;
    private final SectionMesher mesher = new SectionMesher();
    private final QuadSlicer slicer = new QuadSlicer();
    private final Matrix4f eyeMatrix = new Matrix4f();
    private final float[] eye = new float[4];
    /** Toward the light, as the last shadow pass took it: for tests. */
    private final float[] shadowLight = new float[3];
    private final Matrix4f shadowClip = new Matrix4f();
    /**
     * How far a section's faces may reach beyond it, in blocks, for telling whether any of them crosses the shadow map's
     * near plane: none reaches out more than one.
     */
    private static final float REACH_BEYOND = 2.0F;
    /** Sections that crossed the shadow map's near plane in the last shadow pass: for tests. */
    private int shadowSectionsCut;
    private TerrainSection[] sections;
    /**
     * Counts the grids made (each {@link #clear()} starts another): builds still running when the grid was replaced
     * (another view distance, another world) come back carrying the old count and are thrown away unseen.
     */
    private int epoch;
    /** The sections nearest the camera first, sorted again when the camera has moved 4 blocks. */
    private TerrainSection[] sorted;
    /** Sections across the view, each way; across the grid (the view and the margin either side). */
    private int viewSections;
    private int gridSections;
    private int ySections;
    // The sections the grid covers start at windowX, windowZ, and those of the view at viewX, viewZ (in sections).
    private int windowX;
    private int windowZ;
    private int viewX;
    private int viewZ;
    private boolean placed;
    private double xSorted = -9999.0;
    private double ySorted = -9999.0;
    private double zSorted = -9999.0;
    // What the last draw of each layer drew, for drawing it again (the depth of fancy water first, then its colour).
    private int lastDrawnLayer = -1;
    // For the debug screen: sections in the grid, drawn, out of view and empty in the last solid pass; draws and
    // vertices of the last frame; time spent building on the game thread.
    private int totalSections;
    private int renderedSections;
    private int offscreenSections;
    private int emptySections;
    private int shadowSections;
    private int failures;
    // Where the game thread's share of building goes, in nanoseconds and counts since the last reset (for the bench):
    // following the camera, putting builds on the card, building near the camera at once, copying the world for the
    // builders (and of that, finding block entities, and copies that loaded chunks).
    private final long[] spent = new long[6];
    private final int[] times = new int[6];
    private static final String[] SPENT = {"follow", "collect", "near", "copy", "tile entities", "loading"};

    public TerrainRenderer(List<TileEntity> globalTileEntities) {
        this.globalTileEntities = globalTileEntities;
        this.builder = new TerrainBuilder(TerrainBuilder.defaultThreads());
    }

    /** Draws another level from now on, or none; {@link #allChanged} must follow before drawing. */
    public void setLevel(Level level) {
        this.level = level;
        this.biomes = level != null ? new BiomeCache(level.getBiomeSource()) : null;
        this.clear();
    }

    /**
     * Starts afresh with a grid for the view distance (0 far to 3 tiny), every section to be built again: when the
     * world, the view distance, the graphics or the block textures change.
     */
    public void allChanged(int viewDistance, Mob camera) {
        TileCopies.invalidate();
        this.clear();
        if (this.level == null) {
            return;
        }

        int dist = 64 << 3 - viewDistance;
        if (dist > 400) {
            dist = 400;
        }

        this.viewSections = dist / 16 + 1;
        this.gridSections = this.viewSections + 2 * MARGIN;
        this.ySections = 8;
        int count = this.gridSections * this.ySections * this.gridSections;
        if (this.buffer == null) {
            this.buffer = new TerrainBuffer();
        }

        // Room on the card for the view, made now.
        long viewCount = (long)this.viewSections * this.ySections * this.viewSections;
        this.buffer.reserve(0, viewCount * SOLID_VERTICES_PER_SECTION);
        this.buffer.reserve(1, viewCount * WATER_VERTICES_PER_SECTION);

        this.sections = new TerrainSection[count];
        this.sorted = new TerrainSection[count];
        for (int i = 0; i < count; i++) {
            this.sections[i] = new TerrainSection(i);
            this.sorted[i] = this.sections[i];
        }

        // The view where the game placed its grid at first, from the world's corner, then round the camera.
        this.placed = false;
        this.xSorted = -9999.0;
        if (camera != null) {
            this.follow(camera.x, camera.y, camera.z);
        } else {
            this.place(this.viewSections * 8 + 8, 0, this.viewSections * 8 + 8);
        }
    }

    /** Lets go of every section's meshes and every build in flight. */
    private void clear() {
        this.epoch++;
        List<TerrainBuilder.Task> queued = this.builder.drainQueued();
        queued.clear();
        TerrainBuilder.Task task;
        while ((task = this.builder.poll()) != null) {
            if (task.mesh != null) {
                task.mesh.free();
            }
        }

        if (this.sections != null) {
            for (TerrainSection s : this.sections) {
                this.freeGeometry(s);
                this.removeTileEntities(s);
            }
        }

        this.sections = null;
        this.sorted = null;
        this.globalTileEntities.clear();
    }

    /** Gives back everything on the graphics card: when the game runs out of memory, or the level goes. */
    public void deleteAll() {
        this.clear();
        if (this.buffer != null) {
            this.buffer.delete();
            this.buffer = null;
        }
    }

    public boolean hasGrid() {
        return this.sections != null;
    }

    /**
     * How far the terrain surely reaches from the camera in every direction, in blocks: half the width of the grid, less
     * 8 blocks because it moves a whole section at a time, and 4 more that the camera can go before it follows.
     */
    public float getTerrainReach() {
        return Math.max(this.viewSections * 8 - 12, 16);
    }

    // ---------------------------------------------------------------- following the camera

    /** Moves the grid round the camera if it has gone 4 blocks since, and sorts the sections nearest first again. */
    public void follow(double x, double y, double z) {
        if (this.sections == null) {
            return;
        }

        double dx = x - this.xSorted;
        double dy = y - this.ySorted;
        double dz = z - this.zSorted;
        if (dx * dx + dy * dy + dz * dz <= 16.0) {
            return;
        }

        this.xSorted = x;
        this.ySorted = y;
        this.zSorted = z;
        this.place(Mth.floor(x), Mth.floor(y), Mth.floor(z));
        for (TerrainSection s : this.sorted) {
            s.distance = s.distanceToSqr(x, y, z);
        }

        Arrays.sort(this.sorted, (a, b) -> Float.compare(a.distance, b.distance));
        // Builds queued for where the camera was are in the wrong order now: their sections queue again.
        for (TerrainBuilder.Task task : this.builder.drainQueued()) {
            if (task.section.building == task.version) {
                task.section.building = -1;
                task.section.dirty = true;
            }
        }
    }

    /**
     * Places the view round the camera at block x, y, z as the game placed its grid (the sections from half the view's
     * width before the camera, less 8 blocks, on), moves the grid's span as little as keeps the view in it, and each slot
     * of the grid to the place of the span that falls to it.
     */
    private void place(int xc, int yc, int zc) {
        int v = this.viewSections;
        int g = this.gridSections;
        // The game's grid covered the blocks from xc - 8 - v * 8 on, v sections' worth: the sections starting in that.
        int vx = Math.floorDiv(xc - 8 - v * 8 + 15, 16);
        int vz = Math.floorDiv(zc - 8 - v * 8 + 15, 16);
        if (!this.placed) {
            this.placed = true;
            this.windowX = vx - MARGIN;
            this.windowZ = vz - MARGIN;
        } else {
            this.windowX = Math.min(vx, Math.max(this.windowX, vx + v - g));
            this.windowZ = Math.min(vz, Math.max(this.windowZ, vz + v - g));
        }

        this.viewX = vx;
        this.viewZ = vz;
        for (int gx = 0; gx < g; gx++) {
            int sx = this.windowX + Math.floorMod(gx - this.windowX, g);
            boolean inX = sx >= vx && sx < vx + v;
            for (int gz = 0; gz < g; gz++) {
                int sz = this.windowZ + Math.floorMod(gz - this.windowZ, g);
                boolean in = inX && sz >= vz && sz < vz + v;
                for (int y = 0; y < this.ySections; y++) {
                    TerrainSection s = this.sections[(gz * this.ySections + y) * g + gx];
                    if (!s.isAt(sx * 16, y * 16, sz * 16)) {
                        this.freeGeometry(s);
                        this.removeTileEntities(s);
                        s.moveTo(sx * 16, y * 16, sz * 16);
                    }

                    this.setInRange(s, in);
                }
            }
        }
    }

    /**
     * Takes a section into the view or out of it: out of it, its block entities leave the list drawn (as they left it
     * when the game's grid moved off them) and it is out of sight; back in, they return.
     */
    private void setInRange(TerrainSection s, boolean in) {
        if (s.inRange == in) {
            return;
        }

        s.inRange = in;
        if (in) {
            this.globalTileEntities.addAll(s.tileEntities);
        } else {
            this.globalTileEntities.removeAll(s.tileEntities);
            s.visible = false;
        }
    }

    // ---------------------------------------------------------------- changes

    /**
     * The blocks from x0, y0, z0 to x1, y1, z1 (inclusive) changed: the sections holding them are built again; with
     * urgent, before the next frame wherever they are.
     */
    public void markDirty(int x0, int y0, int z0, int x1, int y1, int z1, boolean urgent) {
        if (this.sections == null) {
            return;
        }

        int sx0 = Mth.intFloorDiv(x0, 16);
        int sy0 = Math.max(Mth.intFloorDiv(y0, 16), 0);
        int sz0 = Mth.intFloorDiv(z0, 16);
        int sx1 = Mth.intFloorDiv(x1, 16);
        int sy1 = Math.min(Mth.intFloorDiv(y1, 16), this.ySections - 1);
        int sz1 = Mth.intFloorDiv(z1, 16);
        for (int sx = sx0; sx <= sx1; sx++) {
            int gx = Math.floorMod(sx, this.gridSections);
            for (int sz = sz0; sz <= sz1; sz++) {
                int gz = Math.floorMod(sz, this.gridSections);
                for (int sy = sy0; sy <= sy1; sy++) {
                    TerrainSection s = this.sections[(gz * this.ySections + sy) * this.gridSections + gx];
                    // Only the slot that covers that place now: another place's change is nothing to it.
                    if (s.isAt(sx * 16, sy * 16, sz * 16)) {
                        s.markDirty();
                        if (urgent) {
                            s.urgent = true;
                        }
                    }
                }
            }
        }
    }

    // ---------------------------------------------------------------- building

    /**
     * The frame's building: puts finished builds on the card, builds at once what changed near the camera, and hands the
     * builders more, as far as the frame's budget goes. The camera is at x, y, z.
     */
    public void update(double x, double y, double z) {
        if (this.sections == null || this.level == null) {
            return;
        }

        long t0 = System.nanoTime();
        this.follow(x, y, z);
        long t1 = System.nanoTime();
        this.collect(UPLOADS_PER_FRAME);
        long t2 = System.nanoTime();
        // What changed near the camera shows in the next frame: built now, on this thread.
        for (TerrainSection s : this.sorted) {
            // Sorted when the camera was up to 4 blocks away from here: (16 + 4 + 1) squared and more is never near.
            if (s.distance > 450.0F) {
                break;
            }

            if (s.dirty && s.inRange && s.distanceToSqr(x, y, z) <= NEAR) {
                this.buildNow(s);
                this.times[2]++;
            }
        }

        long t3 = System.nanoTime();
        this.schedule();
        this.spent[0] += t1 - t0;
        this.spent[1] += t2 - t1;
        this.spent[2] += t3 - t2;
        this.spent[3] += System.nanoTime() - t3;
    }

    /** Builds now, on this thread, every section marked urgent: before anything of the frame is drawn. */
    public void buildUrgent() {
        if (this.sections == null || this.level == null) {
            return;
        }

        for (TerrainSection s : this.sections) {
            if (s.urgent && s.dirty && s.inRange) {
                this.buildNow(s);
            }
        }
    }

    /** Puts up to max finished builds on the card. */
    private void collect(int max) {
        TerrainBuilder.Task task;
        for (int i = 0; i < max && (task = this.builder.poll()) != null; i++) {
            this.times[1]++;
            SectionMesh mesh = task.mesh;
            if (task.epoch != this.epoch || this.sections == null) {
                // Built for a grid since replaced: its section is gone.
                if (mesh != null) {
                    mesh.free();
                }

                continue;
            }

            TerrainSection s = task.section;
            // Versions only grow, a move included, so this build is the one in flight exactly when they match.
            if (s.building == task.version) {
                s.building = -1;
            }

            if (task.failure != null) {
                this.failures++;
                System.out.println("[terrain] building the section at " + task.x + " " + task.y + " " + task.z + " failed: " + task.failure);
                task.failure.printStackTrace(System.out);
                // Built again later, as if changed.
                if (s.isAt(task.x, task.y, task.z)) {
                    s.markDirty();
                }

                continue;
            }

            boolean current = s.isAt(task.x, task.y, task.z)
                && mesh.generation == TileCopies.generation()
                && task.version >= s.applied;
            if (current) {
                this.apply(s, mesh, task.tileEntities, task.version);
            } else {
                mesh.free();
            }
        }
    }

    /**
     * Hands the builders the sections waiting to be built, in view before out of view, nearest first. Copying the world
     * round a section whose chunks are not all loaded yet loads them, or generates and populates them, which is the
     * dearest thing a frame can do: one such section a frame, so that flying into new land streams it in rather than
     * stalling.
     */
    private void schedule() {
        // Room in the queue, counted once (asking the queue its size takes its lock): what is taken from it meanwhile
        // only makes more room.
        int room = this.builder.threads() * 3 - this.builder.inFlight();
        if (room <= 0) {
            return;
        }

        long deadline = System.nanoTime() + CAPTURE_BUDGET;
        boolean any = false;
        boolean loaded = false;
        for (int pass = 0; pass < 2; pass++) {
            for (TerrainSection s : this.sorted) {
                if (!s.dirty || s.building >= 0 || !s.inRange || s.visible != (pass == 0)) {
                    continue;
                }

                if (room <= 0 || any && System.nanoTime() > deadline) {
                    return;
                }

                boolean loads = !this.chunksLoaded(s);
                if (loads) {
                    if (loaded) {
                        continue;
                    }

                    loaded = true;
                }

                long start = System.nanoTime();
                this.submit(s);
                room--;
                this.times[3]++;
                if (loads) {
                    this.spent[5] += System.nanoTime() - start;
                    this.times[5]++;
                }

                any = true;
            }
        }
    }

    /** Whether the chunks a copy of the world round a section reads (its own and the eight round it) are all loaded. */
    private boolean chunksLoaded(TerrainSection s) {
        net.minecraft.world.level.chunk.ChunkSource source = this.level.getChunkSource();
        int cx = s.x >> 4;
        int cz = s.z >> 4;
        for (int x = cx - 1; x <= cx + 1; x++) {
            for (int z = cz - 1; z <= cz + 1; z++) {
                if (!source.hasChunk(x, z)) {
                    return false;
                }
            }
        }

        return true;
    }

    /** Copies the world round a section and queues it for the builders. */
    private void submit(TerrainSection s) {
        SectionSnapshot snapshot = this.builder.snapshot();
        snapshot.capture(this.level, s.x >> 4, s.y >> 4, s.z >> 4, this.biomes);
        long start = System.nanoTime();
        List<TileEntity> tileEntities = this.findTileEntities(s, snapshot);
        this.spent[4] += System.nanoTime() - start;
        this.times[4]++;
        s.dirty = false;
        s.urgent = false;
        s.building = s.version;
        this.builder.submit(new TerrainBuilder.Task(s, s.version, TileCopies.generation(), this.epoch, snapshot, tileEntities));
    }

    /** Builds a section now, on this thread, and puts it on the card. */
    private void buildNow(TerrainSection s) {
        SectionSnapshot snapshot = this.builder.snapshot();
        snapshot.capture(this.level, s.x >> 4, s.y >> 4, s.z >> 4, this.biomes);
        List<TileEntity> tileEntities = this.findTileEntities(s, snapshot);
        int version = s.version;
        s.dirty = false;
        s.urgent = false;
        SectionMesh mesh;
        try {
            mesh = this.mesher.build(snapshot, s.x, s.y, s.z, TileCopies.generation());
        } finally {
            this.builder.recycle(snapshot);
        }

        try {
            this.slicer.slice(mesh);
        } catch (RuntimeException e) {
            mesh.free();
            throw e;
        }

        this.apply(s, mesh, tileEntities, version);
    }

    /**
     * The block entities in a section that have renderers of their own, found on the game thread when its world is
     * copied, as the game always did when building it (asking for one makes it, for a block that should have one). The
     * blocks are looked for in the copy just taken, which holds the same, faster than in the world.
     */
    private List<TileEntity> findTileEntities(TerrainSection s, SectionSnapshot snapshot) {
        List<TileEntity> found = null;
        for (int y = s.y; y < s.y + 16; y++) {
            for (int z = s.z; z < s.z + 16; z++) {
                for (int x = s.x; x < s.x + 16; x++) {
                    int id = snapshot.getTile(x, y, z);
                    if (id > 0 && Tile.isEntityTile[id]) {
                        TileEntity te = this.level.getTileEntity(x, y, z);
                        if (TileEntityRenderDispatcher.instance.hasRenderer(te)) {
                            if (found == null) {
                                found = new ArrayList<>();
                            }

                            found.add(te);
                        }
                    }
                }
            }
        }

        return found != null ? found : new ArrayList<TileEntity>();
    }

    /** Puts a section's new meshes on the card in place of its old ones, and its block entities in the list drawn. */
    private void apply(TerrainSection s, SectionMesh mesh, List<TileEntity> tileEntities, int version) {
        try {
            this.freeGeometry(s);
            for (int l = 0; l < SectionMesh.LAYERS; l++) {
                s.rendered[l] = mesh.rendered[l];
                if (mesh.rendered[l] && mesh.layers[l] != null && mesh.layers[l].vertexCount > 0) {
                    s.start[l] = this.buffer.upload(l, mesh.layers[l].data, mesh.layers[l].vertexCount);
                    s.count[l] = mesh.layers[l].vertexCount;
                }
            }

            s.slots = s.start[0] >= 0L ? mesh.slots : null;
            s.bounds = s.start[0] >= 0L ? mesh.bounds : null;
            s.visibility = mesh.visibility;
            s.built = true;
            s.skyLit = mesh.touchedSky;
            s.applied = version;
            if (s.inRange && (!s.tileEntities.isEmpty() || !tileEntities.isEmpty())) {
                HashSet<TileEntity> before = new HashSet<>(s.tileEntities);
                HashSet<TileEntity> added = new HashSet<>(tileEntities);
                added.removeAll(before);
                this.globalTileEntities.addAll(added);
                before.removeAll(tileEntities);
                this.globalTileEntities.removeAll(before);
            }

            s.tileEntities = tileEntities;
            updates++;
        } finally {
            mesh.free();
        }
    }

    private void freeGeometry(TerrainSection s) {
        s.slots = null;
        s.bounds = null;
        for (int l = 0; l < SectionMesh.LAYERS; l++) {
            if (s.start[l] >= 0L) {
                this.buffer.free(s.start[l], s.count[l]);
                s.start[l] = -1L;
                s.count[l] = 0;
            }
        }
    }

    private void removeTileEntities(TerrainSection s) {
        if (!s.tileEntities.isEmpty()) {
            this.globalTileEntities.removeAll(s.tileEntities);
            s.tileEntities = new ArrayList<>();
        }
    }

    // ---------------------------------------------------------------- for the test harness

    /** How many sections are waiting to be built or being built; with visibleOnly, only those in view. */
    public int countDirty(boolean visibleOnly) {
        if (this.sections == null) {
            return 0;
        }

        int count = 0;
        for (TerrainSection s : this.sections) {
            if (s.inRange && s.isPending() && (!visibleOnly || s.visible)) {
                count++;
            }
        }

        return count;
    }

    /**
     * Builds what waits, nearest first, on this thread until the deadline (System.nanoTime) passes, after putting on the
     * card what the builders finished; with visibleOnly, only what is in view. Returns how many it built.
     */
    public int rebuildDirty(Mob camera, long deadline, boolean visibleOnly) {
        if (this.sections == null || this.level == null) {
            return 0;
        }

        this.follow(camera.x, camera.y, camera.z);
        this.collect(Integer.MAX_VALUE);
        int built = 0;
        for (TerrainSection s : this.sorted) {
            if (built > 0 && System.nanoTime() > deadline) {
                break;
            }

            if (s.dirty && s.inRange && (!visibleOnly || s.visible)) {
                this.buildNow(s);
                built++;
            }
        }

        return built;
    }

    // ---------------------------------------------------------------- drawing

    /**
     * Works out which sections are in view, every frame, for the camera at camX, camY, camZ (the frustum's own place):
     * those in the frustum that a line of sight from the eye can reach.
     *
     * <p>Lines of sight pass through what does not block the view, and so from one section to the next only through
     * faces that connect within each ({@link SectionVisibility}); and a straight one only ever goes on away from the
     * eye's section along each axis. So the search starts at the eye's section, open every way, and goes out layer by
     * layer (one section further each time, so that by the time a section is gone through every way into it is known),
     * from each section only away from the eye, only by the faces that connect to those lines of sight came in by, and
     * only into sections in the frustum. A section the search reaches may be seen and is drawn; one it does not reach
     * cannot be, and is not. A section not built since it changed is taken to connect everything. It is reached even if
     * only the face of it next to a section seen is, which is all of it that could be seen from there (no block draws
     * beyond its own place).
     *
     * <p>Every section waiting to be built that is reached counts as in view (an empty section the world just filled
     * must, to be built first and waited for). Off ({@link #occlusionCulling}), or when the eye cannot be found, it goes
     * by the frustum alone, as the game did.
     */
    public void cull(Culler culler, double camX, double camY, double camZ) {
        if (this.sections == null) {
            return;
        }

        if (!occlusionCulling || !this.findEyeOffset(this.eyeOffset)) {
            this.cullByFrustum(culler);
            return;
        }

        int ox = Mth.floor(camX + this.eyeOffset[0]) >> 4;
        int oy = Mth.floor(camY + this.eyeOffset[1]) >> 4;
        int oz = Mth.floor(camZ + this.eyeOffset[2]) >> 4;
        int search = ++this.searches;
        for (TerrainSection s : this.sections) {
            s.visible = false;
        }

        int count = 0;
        TerrainSection origin = null;
        if (oy >= 0 && oy < this.ySections) {
            origin = this.sectionAt(ox, oy, oz);
            if (origin == null) {
                this.cullByFrustum(culler);
                return;
            }

            origin.searched = search;
            origin.inFrustum = true;
            origin.entries = ALL_FACES;
            this.layer[count++] = origin;
        } else {
            // From above the world or below it, lines of sight come in through the top or the bottom of it.
            int sy = oy >= this.ySections ? this.ySections - 1 : 0;
            int face = oy >= this.ySections ? 1 : 0;
            for (TerrainSection s : this.sections) {
                if (s.inRange && s.y >> 4 == sy && culler.isVisible(s.bb)) {
                    s.searched = search;
                    s.inFrustum = true;
                    s.entries = 1 << face;
                    count = this.addTo(true, count, s);
                }
            }
        }

        int reached = 0;
        while (count > 0) {
            int next = 0;
            for (int i = 0; i < count; i++) {
                TerrainSection s = this.layer[i];
                s.visible = true;
                reached++;
                int sx = s.x >> 4;
                int sy = s.y >> 4;
                int sz = s.z >> 4;
                int exits;
                if (s == origin) {
                    exits = ALL_FACES;
                } else {
                    long visibility = s.built && !s.isPending() ? s.visibility : SectionVisibility.ALL;
                    exits = SectionVisibility.exits(visibility, s.entries);
                }

                // Only away from the eye's section.
                if (sy > oy) {
                    exits &= ~(1 << 0);
                } else if (sy < oy) {
                    exits &= ~(1 << 1);
                }

                if (sz > oz) {
                    exits &= ~(1 << 2);
                } else if (sz < oz) {
                    exits &= ~(1 << 3);
                }

                if (sx > ox) {
                    exits &= ~(1 << 4);
                } else if (sx < ox) {
                    exits &= ~(1 << 5);
                }

                for (int face = 0; face < SectionVisibility.FACES; face++) {
                    if ((exits >> face & 1) == 0) {
                        continue;
                    }

                    TerrainSection n = this.sectionAt(sx + FACE_X[face], sy + FACE_Y[face], sz + FACE_Z[face]);
                    if (n == null) {
                        continue;
                    }

                    if (n.searched != search) {
                        n.searched = search;
                        n.entries = 0;
                        n.inFrustum = culler.isVisible(n.bb);
                        if (n.inFrustum) {
                            next = this.addTo(false, next, n);
                        }
                    }

                    n.entries |= 1 << (face ^ 1);
                }
            }

            TerrainSection[] swap = this.layer;
            this.layer = this.nextLayer;
            this.nextLayer = swap;
            count = next;
        }

        this.reachedSections = reached;
    }

    /** Adds a section to the layer being gone through (current) or the next; returns the new count. */
    private int addTo(boolean current, int count, TerrainSection s) {
        TerrainSection[] list = current ? this.layer : this.nextLayer;
        if (count == list.length) {
            list = java.util.Arrays.copyOf(list, count * 2);
            if (current) {
                this.layer = list;
            } else {
                this.nextLayer = list;
            }
        }

        list[count] = s;
        return count + 1;
    }

    /** The section of the view at section x, y, z, or null if the grid holds none there in the view. */
    private TerrainSection sectionAt(int x, int y, int z) {
        if (y < 0 || y >= this.ySections) {
            return null;
        }

        int g = this.gridSections;
        TerrainSection s = this.sections[(Math.floorMod(z, g) * this.ySections + y) * g + Math.floorMod(x, g)];
        return s.inRange && s.isAt(x << 4, y << 4, z << 4) ? s : null;
    }

    /** As the game culled: every section with something to draw, or waiting to be built, in the frustum. */
    private void cullByFrustum(Culler culler) {
        int reached = 0;
        for (TerrainSection s : this.sections) {
            if (s.inRange && (!s.isEmpty() || s.isPending())) {
                s.visible = culler.isVisible(s.bb);
            } else if (!s.inRange) {
                s.visible = false;
            }

            if (s.visible) {
                reached++;
            }
        }

        this.reachedSections = reached;
    }

    /** Where the eye is from the camera's place, by the model-view drawn with now; false if it cannot be inverted. */
    private boolean findEyeOffset(float[] out) {
        Matrix4f m = this.eyeMatrix.set(RenderSystem.getModelView());
        if (!m.invert()) {
            return false;
        }

        m.transform(0.0F, 0.0F, 0.0F, 1.0F, out);
        if (out[3] == 0.0F) {
            return false;
        }

        out[0] /= out[3];
        out[1] /= out[3];
        out[2] /= out[3];
        return true;
    }

    /**
     * Draws a layer (0 solid, 1 water and ice) of every section in view, nearest first, for the camera at x, y, z, with
     * the current state. Returns how many sections it drew.
     */
    public int render(int layer, double x, double y, double z) {
        if (this.sections == null || this.buffer == null) {
            return 0;
        }

        if (layer == 0) {
            this.totalSections = 0;
            this.renderedSections = 0;
            this.offscreenSections = 0;
            this.emptySections = 0;
        }

        Offsets o = new Offsets(x, y, z);
        // The solid layer leaves out the groups of faces turned away from the eye all through their section, which the
        // graphics card would drop anyway, when it does drop faces turned away.
        boolean faces = layer == 0 && faceCulling && this.findEye(this.eye);
        int drawn = 0;
        this.buffer.beginDraws();
        for (TerrainSection s : this.sorted) {
            if (!s.inRange) {
                continue;
            }

            if (layer == 0) {
                this.totalSections++;
                if (!s.rendered[0]) {
                    this.emptySections++;
                } else if (!s.visible) {
                    this.offscreenSections++;
                } else {
                    this.renderedSections++;
                }
            }

            if (s.visible && s.rendered[layer] && s.start[layer] >= 0L) {
                float ox = o.x(s.x);
                float oy = o.y(s.y);
                float oz = o.z(s.z);
                if (layer == 0 && s.slots != null) {
                    int groups = faces ? facingGroups(s.bounds, this.eye[0] - ox, this.eye[1] - oy, this.eye[2] - oz) : QuadSlicer.ALL;
                    this.addGroups(s, groups, ox, oy, oz);
                } else {
                    this.buffer.addDraw(s.start[layer], s.count[layer], ox, oy, oz);
                }

                drawn++;
            }
        }

        // Water is blended over what is behind it, so its order shows: kept exactly. Solid blocks go page by page.
        this.buffer.sendDraws(layer != 0);
        this.buffer.draw();
        this.lastDrawnLayer = layer;
        return drawn;
    }

    /** Draws the sections the last {@link #render} drew again: fancy water is drawn twice, its depth first. */
    public void renderSameAsLast(int layer) {
        if (this.buffer != null && this.lastDrawnLayer == layer) {
            this.buffer.draw();
        }
    }

    /**
     * Draws the solid layer of every section in the shadow-casting box (culled by the sun's culler, wherever the camera
     * looks), into the shadow map, for the camera at x, y, z. Returns how many sections it drew.
     */
    public int renderShadow(Culler culler, double x, double y, double z) {
        if (this.sections == null || this.buffer == null) {
            return 0;
        }

        Offsets o = new Offsets(x, y, z);
        // Toward the light: the way the map looks along, the model-view's third row (SunShadow turns the world so the
        // light lies along z), and so exactly the way the map is drawn along.
        Matrix4f view = RenderSystem.getModelView();
        this.shadowLight[0] = view.get(2, 0);
        this.shadowLight[1] = view.get(2, 1);
        this.shadowLight[2] = view.get(2, 2);
        int groups = shadowCulling ? shadowGroups(this.shadowLight[0], this.shadowLight[1], this.shadowLight[2], shadowEdgeOn, false) : QuadSlicer.ALL;
        // A section that light can reach through what the pass does not draw keeps the faces of its solid blocks turned
        // away from the light (see openToLight).
        int cutGroups = shadowCulling ? shadowGroups(this.shadowLight[0], this.shadowLight[1], this.shadowLight[2], shadowEdgeOn, true) : QuadSlicer.ALL;
        Matrix4f clip = this.shadowClip.set(RenderSystem.getProjection()).multiply(view);
        this.shadowSectionsCut = 0;
        int drawn = 0;
        this.buffer.beginDraws();
        for (TerrainSection s : this.sections) {
            if (s.inRange && s.rendered[0] && s.start[0] >= 0L && culler.isVisible(s.bb)) {
                if (s.slots != null) {
                    float ox = o.x(s.x);
                    float oy = o.y(s.y);
                    float oz = o.z(s.z);
                    boolean cut = groups != cutGroups && this.openToLight(s, clip, ox, oy, oz);
                    if (cut) {
                        this.shadowSectionsCut++;
                    }

                    this.addGroups(s, cut ? cutGroups : groups, ox, oy, oz);
                } else {
                    this.buffer.addDraw(s.start[0], s.count[0], o.x(s.x), o.y(s.y), o.z(s.z));
                }

                drawn++;
            }
        }

        this.shadowSections = drawn;
        this.buffer.sendDraws(false);
        this.buffer.draw();
        this.lastDrawnLayer = -1;
        return this.shadowSections;
    }

    /**
     * Adds a draw of each run of a section's solid groups that are among those given (bits by {@link QuadSlicer}'s
     * groups), empty groups joining the runs either side.
     */
    private void addGroups(TerrainSection s, int groups, float ox, float oy, float oz) {
        int[] slots = s.slots;
        int from = -1;
        for (int g = 0; g <= QuadSlicer.SLOTS; g++) {
            boolean in = g < QuadSlicer.SLOTS && ((groups >> g & 1) != 0 || slots[g] == slots[g + 1]);
            if (in) {
                if (from < 0) {
                    from = g;
                }
            } else if (from >= 0) {
                int first = slots[from];
                int quads = slots[g] - first;
                if (quads > 0) {
                    this.buffer.addDraw(s.start[0] + first * 4L, quads * 4, ox, oy, oz);
                }

                from = -1;
            }
        }
    }

    /**
     * The groups that can show to an eye at ex, ey, ez relative to a section's corner, whose groups' nearest planes are
     * the bounds given: each way's unless the eye is behind the plane of the nearest face going that way, and those that
     * face no one way.
     */
    static int facingGroups(float[] bounds, float ex, float ey, float ez) {
        int groups = 1 << QuadSlicer.NO_SHADOW | 1 << QuadSlicer.UNALIGNED;
        float[] e = {ex, ey, ez};
        for (int f = 0; f < 6; f++) {
            float along = e[f >> 1];
            boolean seen = (f & 1) == 0 ? along > bounds[f] - BEHIND : along < bounds[f] + BEHIND;
            if (seen) {
                groups |= 1 << QuadSlicer.SOLID_SLOT[f] | 1 << QuadSlicer.OTHER_SLOT[f];
            }
        }

        return groups;
    }

    /**
     * Whether light may reach a section through what the shadow pass does not draw. Solid blocks' faces turned away from
     * the light can be left out only where every ray from the light meets a face turned toward it first: where the
     * blocks it passes through on the way are all drawn, closed in by their own faces and their neighbours'. They are not
     * beyond the view (a block at its edge has no face against a solid block beyond it, so the ground there is cut open)
     * nor beyond the map's near plane (cut off there). So this asks whether the box the section's faces lie in, moved
     * toward the light until it is above the world (where nothing is), leaves the view or crosses the near plane. The
     * light lies across x (the sun goes over in the y-z plane), so the view's edges in z are the ones that count. m is the
     * map's projection times its model-view; ox, oy, oz the section's corner from the camera.
     */
    private boolean openToLight(TerrainSection s, Matrix4f m, float ox, float oy, float oz) {
        float ly = this.shadowLight[1];
        float lz = this.shadowLight[2];
        if (!(ly > 0.0F)) {
            return true;
        }

        // From the box's lowest point up to the world's top: how far toward the light, and how far that goes in z.
        float t = (128.0F - (s.y - REACH_BEYOND)) / ly;
        float dz = t * lz;
        float z0 = s.z - REACH_BEYOND;
        float z1 = s.z + 16.0F + REACH_BEYOND;
        if (z1 + Math.max(dz, 0.0F) > (this.viewZ + this.viewSections) * 16 || z0 + Math.min(dz, 0.0F) < this.viewZ * 16) {
            return true;
        }

        // The box and the box moved that far: if any corner of either is beyond the near plane, the box between does.
        float dy = t * ly;
        for (int i = 0; i < 16; i++) {
            float x = ox + ((i & 1) == 0 ? -REACH_BEYOND : 16.0F + REACH_BEYOND);
            float y = oy + ((i & 2) == 0 ? -REACH_BEYOND : 16.0F + REACH_BEYOND) + ((i & 8) == 0 ? 0.0F : dy);
            float z = oz + ((i & 4) == 0 ? -REACH_BEYOND : 16.0F + REACH_BEYOND) + ((i & 8) == 0 ? 0.0F : dz);
            float cz = m.get(2, 0) * x + m.get(2, 1) * y + m.get(2, 2) * z + m.get(2, 3);
            float cw = m.get(3, 0) * x + m.get(3, 1) * y + m.get(3, 2) * z + m.get(3, 3);
            if (cz < -cw) {
                return true;
            }
        }

        return false;
    }

    /**
     * The groups that can show in the shadow map of a light lying the way lx, ly, lz (toward it): each way's facing the
     * light; of those facing away, all but solid blocks' faces (all, with solidBack); those edge on to it only if asked
     * (see {@link #shadowEdgeOn}); and what faces no one way. What casts no shadow is left out.
     */
    static int shadowGroups(float lx, float ly, float lz, boolean edgeOn, boolean solidBack) {
        int groups = 1 << QuadSlicer.UNALIGNED;
        float[] l = {lx, ly, lz};
        for (int f = 0; f < 6; f++) {
            float toward = (f & 1) == 0 ? l[f >> 1] : -l[f >> 1];
            if (toward > 0.0F || toward == 0.0F && edgeOn || toward < 0.0F && solidBack) {
                groups |= 1 << QuadSlicer.SOLID_SLOT[f] | 1 << QuadSlicer.OTHER_SLOT[f];
            } else if (toward < 0.0F) {
                groups |= 1 << QuadSlicer.OTHER_SLOT[f];
            }
        }

        return groups;
    }

    /**
     * Finds where the eye is, relative to the camera's place the sections' offsets are reckoned from, into out; false
     * unless faces turned away are dropped, and the camera is one whose faces turned toward it are the counter-clockwise
     * ones: a plain perspective (any zoom or shift of the picture), neither it nor the model-view mirrored.
     */
    private boolean findEye(float[] out) {
        Matrix4f p = RenderSystem.getProjection();
        if (!RenderSystem.isCullEnabled()
            || p.get(3, 0) != 0.0F || p.get(3, 1) != 0.0F || p.get(3, 2) != -1.0F || p.get(3, 3) != 0.0F
            || p.get(0, 3) != 0.0F || p.get(1, 3) != 0.0F
            || p.get(0, 0) * p.get(1, 1) - p.get(0, 1) * p.get(1, 0) <= 0.0F) {
            return false;
        }

        Matrix4f m = this.eyeMatrix.set(RenderSystem.getModelView());
        float det = m.get(0, 0) * (m.get(1, 1) * m.get(2, 2) - m.get(1, 2) * m.get(2, 1))
            - m.get(0, 1) * (m.get(1, 0) * m.get(2, 2) - m.get(1, 2) * m.get(2, 0))
            + m.get(0, 2) * (m.get(1, 0) * m.get(2, 1) - m.get(1, 1) * m.get(2, 0));
        if (!(det > 0.0F) || !m.invert()) {
            return false;
        }

        m.transform(0.0F, 0.0F, 0.0F, 1.0F, out);
        if (out[3] == 0.0F) {
            return false;
        }

        out[0] /= out[3];
        out[1] /= out[3];
        out[2] /= out[3];
        return true;
    }

    /**
     * Sections' corners relative to a camera, as floats that add up exactly. The camera's place is split into whole
     * blocks and a fraction kept to 1/4096 of a block, so each corner (whole blocks less that fraction) is exact in a
     * float well past the view distance, and a vertex on the shared edge of two sections comes out the same to the bit
     * from either: no cracks between them, without making each a hair bigger as the game used to.
     */
    private static final class Offsets {
        private final long xi;
        private final long yi;
        private final long zi;
        private final double xf;
        private final double yf;
        private final double zf;

        Offsets(double x, double y, double z) {
            this.xi = (long)Math.floor(x);
            this.yi = (long)Math.floor(y);
            this.zi = (long)Math.floor(z);
            this.xf = Math.floor((x - this.xi) * 4096.0) / 4096.0;
            this.yf = Math.floor((y - this.yi) * 4096.0) / 4096.0;
            this.zf = Math.floor((z - this.zi) * 4096.0) / 4096.0;
        }

        float x(int sectionX) {
            return (float)((sectionX - this.xi) - this.xf);
        }

        float y(int sectionY) {
            return (float)((sectionY - this.yi) - this.yf);
        }

        float z(int sectionZ) {
            return (float)((sectionZ - this.zi) - this.zf);
        }
    }

    // ---------------------------------------------------------------- the debug screen

    /**
     * Where the game thread's share of building went since the last call, per frame over the frames given: for the
     * benchmark's report. Starts counting afresh.
     */
    public String takeBuildTimes(int frames) {
        StringBuilder text = new StringBuilder("game thread ms/frame:");
        for (int i = 0; i < SPENT.length; i++) {
            text.append(String.format(Locale.ROOT, " %s %.3f (%d)", SPENT[i], this.spent[i] / 1.0E6 / Math.max(1, frames), this.times[i]));
            this.spent[i] = 0L;
            this.times[i] = 0;
        }

        return text.toString();
    }

    /** Toward the light, as the last shadow pass took it from its model-view: x, y, z. */
    public float[] lastShadowLight() {
        return this.shadowLight.clone();
    }

    /** "C: drawn/total. F: out of view, E: empty", as the game always showed it. */
    public String gatherStats() {
        return "C: " + this.renderedSections + "/" + this.totalSections + ". F: " + this.offscreenSections + ", E: " + this.emptySections;
    }

    /** What the terrain costs: builds in flight, the vertex buffer, shadow sections, failures. */
    public String gatherBuildStats() {
        if (this.buffer == null) {
            return "T: none";
        }

        TerrainBuffer b = this.buffer;
        return String.format(Locale.ROOT, "T: %d builders, %d in flight, %d waiting; %.1f MB in %d pages, %d ranges (%d free), %d seen, %d shadow (%d cut)%s",
            this.builder.threads(), this.builder.inFlight(), this.countDirty(false) - this.builder.inFlight(),
            b.usedVertices() * (double)net.minecraft.client.renderer.gpu.VertexLayout.STRIDE / 1048576.0, b.pages(), b.ranges(), b.freeRanges(),
            this.reachedSections, this.shadowSections, this.shadowSectionsCut, this.failures > 0 ? ", " + this.failures + " failed" : "");
    }
}
