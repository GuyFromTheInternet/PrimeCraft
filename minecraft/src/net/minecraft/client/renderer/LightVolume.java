package net.minecraft.client.renderer;

import java.nio.ByteBuffer;
import java.util.Arrays;
import java.util.HashSet;
import java.util.Locale;
import net.minecraft.client.MemoryTracker;
import net.minecraft.client.renderer.gpu.FrameUniforms;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.chunk.ChunkSource;
import net.minecraft.world.level.chunk.LevelChunk;
import net.minecraft.world.level.tile.Tile;
import org.lwjgl.opengl.GL46C;
import org.lwjgl.system.MemoryUtil;
import util.Mth;

/**
 * The light round the camera, in a grid of cells a block each, for the shaders to read at every corner they light,
 * blended over the cells round it the way smooth lighting blends the light of the blocks round a corner (see
 * {@code core.vsh}):
 * <ul>
 * <li>The world's light: each block's sky light and block light as the game's own light engine has it, whether the
 * block is open (not one that stops light), and whether it hides the corners round it and walls off a corner's place,
 * as {@link TileRenderer} lights corners. Entities, particles and the rain are lit by it at each of their corners, so
 * that their light changes smoothly as they move instead of a block at a time.
 * <li>The moving lights: a torch, glowstone or a jack-o'-lantern held or dropped, anything on fire, a ghast's fireball,
 * lightning, a lit TNT block (see {@link LightSources}). Each spreads as block light spreads, a level less a block,
 * through open cells only, so walls stop it. It is worked out again in a frame in which one of them moved or the blocks
 * round them changed, and it lights everything, the world's blocks too.
 * <li>The falling blocks: how much of each cell they fill, and how much less sky light and block light they leave the
 * cells round them, as the blocks they were and will be do (see {@link FallingLight}). The world's blocks round one are
 * shaded by it as by a block there, so nothing changes as it goes over from block to falling and back.
 * </ul>
 * <p>
 * The grid is {@link #SIZE} blocks across and the world's {@link #HEIGHT} high, and wraps round in x and z (the block at
 * x is in cell x mod SIZE), so as the camera moves on only the chunks coming into it are read, and a section of a chunk
 * is read again when its blocks or their light change. The shaders leave closed cells out of their blends, so that a
 * wall neither darkens the floor beside it nor lets light through to its other side, and they leave out the cells of
 * chunks not yet read, falling back on the light a thing was drawn with.
 */
public final class LightVolume {
    /** The grid's width and depth in blocks. */
    public static final int SIZE = 256;
    /** The grid's height: the world's. */
    public static final int HEIGHT = 128;
    private static final int CELLS = SIZE * HEIGHT * SIZE;
    private static final int CHUNKS = SIZE / 16;
    private static final int SECTIONS = HEIGHT / 16;
    private static final int BRICKS = CHUNKS * SECTIONS * CHUNKS;
    /** Texture units core.vsh reads the grid from. */
    private static final int WORLD_UNIT = 3;
    private static final int DYNAMIC_UNIT = 4;
    private static final int FALLING_UNIT = 6;
    /** How far from the camera the falling blocks shade what is round them: as far as core.vsh trusts the grid. */
    private static final double FALLING_REACH = 112.0;
    /**
     * The world grid's fourth byte, for core.vsh to light a corner again as TileRenderer.lightCorners lit it: whether a
     * block hides the corners round it from the light all round (ambient occlusion), and whether it walls off a corner's
     * place (two that do, beside the place in front of a face, stand the first for the place between them).
     */
    private static final byte HIDES = 1;
    private static final byte WALLS = 2;
    /** Those of each block id. */
    private static final byte[] FLAGS = new byte[256];
    /** The six cells beside a cell. */
    private static final int[] SIDE_X = {1, -1, 0, 0, 0, 0};
    private static final int[] SIDE_Y = {0, 0, 1, -1, 0, 0};
    private static final int[] SIDE_Z = {0, 0, 0, 0, 1, -1};
    /**
     * How far from the camera a moving light is drawn, in blocks, and from where it fades away. The camera is always at
     * least 112 blocks inside the grid, so the light reaches no further than the grid.
     */
    private static final float LIGHT_REACH = 88.0F;
    private static final float LIGHT_FADE = 72.0F;
    private static final int MAX_LIGHTS = 64;
    /** How long a frame may spend reading chunks into the grid, in nanoseconds; at least one chunk is always read. */
    private static final long FILL_BUDGET = 1500000L;
    /** A closed cell: the moving lights do not get into it. */
    private static final byte CLOSED = 15;
    /** The block light each block id takes, as the game's light engine has it: 1 (air) to 15 (closed). */
    private static final byte[] COST = new byte[256];
    /** The grid's chunks by their place from the camera's chunk, nearest first. */
    private static final int[] ORDER = new int[CHUNKS * CHUNKS];

    static {
        long[] byDistance = new long[ORDER.length];
        for (int dz = -CHUNKS / 2; dz < CHUNKS / 2; dz++) {
            for (int dx = -CHUNKS / 2; dx < CHUNKS / 2; dx++) {
                int i = (dz + CHUNKS / 2) * CHUNKS + dx + CHUNKS / 2;
                long d = (long)((2 * dx + 1) * (2 * dx + 1) + (2 * dz + 1) * (2 * dz + 1));
                byDistance[i] = d << 16 | (long)(dx + CHUNKS / 2) << 8 | (long)(dz + CHUNKS / 2);
            }
        }

        Arrays.sort(byDistance);
        for (int i = 0; i < ORDER.length; i++) {
            ORDER[i] = (int)(byDistance[i] & 0xFFFF);
        }
    }

    /** The block light each cell takes, 1 to 15 (closed). */
    private final byte[] costs = new byte[CELLS];
    /** The moving lights' level in each cell, times 16. */
    private final byte[] dynamic = new byte[CELLS];
    private final int worldTexture;
    private final int dynamicTexture;
    private final ByteBuffer worldStaging = MemoryTracker.createByteBuffer(16 * 16 * 16 * 4);
    private final ByteBuffer dynamicStaging = MemoryTracker.createByteBuffer(16 * 16 * 16);

    // The light round the falling blocks where they are drawn this frame (see moveFallingBlocks); the bricks of the grid
    // it changes, this frame and last, which are sent again; and the camera they are near.
    private final FallingLight fallingLight = new FallingLight();
    private final int fallingTexture;
    private final ByteBuffer fallingStaging = MemoryTracker.createByteBuffer(16 * 16 * 16 * 4);
    private HashSet<Integer> fallingBricks = new HashSet<>();
    private HashSet<Integer> lastFallingBricks = new HashSet<>();
    private double fallingCamX;
    private double fallingCamZ;

    // The chunk in each of the grid's places, by (z & 15) * 16 + (x & 15), whether it was there to read, and which of
    // its sections are to be read (again).
    private final int[] slotX = new int[CHUNKS * CHUNKS];
    private final int[] slotZ = new int[CHUNKS * CHUNKS];
    private final boolean[] slotRead = new boolean[CHUNKS * CHUNKS];
    private final int[] slotDirty = new int[CHUNKS * CHUNKS];

    // The moving lights: this frame's (LightSources.STRIDE floats each), last frame's rounded, the cells they lit, the
    // buckets of cells still to spread from by their light, and the bricks of 16 cells a side to send to the graphics
    // card, by (z >> 4) * 128 + (y >> 4) * 16 + (x >> 4) of their cells in the grid.
    private final LightSources sources = new LightSources();
    private final float[] lights = new float[MAX_LIGHTS * LightSources.STRIDE];
    private final long[] lastLights = new long[MAX_LIGHTS * LightSources.STRIDE];
    private int lastLightCount;
    private boolean lightsStale = true;
    private int[] lit = new int[4096];
    private int litCount;
    private final int[][] queue = new int[241][];
    private final int[] queued = new int[241];
    private final boolean[] dynamicDirty = new boolean[BRICKS];
    /** Whether falling blocks shade the moving lights this frame. */
    private boolean fallingShade;

    // What the grid costs, for the debug screen: the sections read last frame, and the time this thread spends on the
    // grid a frame, in milliseconds, smoothed over frames.
    private int sectionsRead;
    private float cpuTime;

    private Level level;
    private boolean sky;
    /** The grid's least corner in the world, in blocks: chunk-aligned, with the camera's chunk in the middle. */
    private int windowX;
    private int windowZ;

    public LightVolume() {
        for (int id = 0; id < 256; id++) {
            int takes = Tile.tiles[id] == null ? 0 : Tile.lightBlock[id];
            COST[id] = (byte)(takes >= 15 ? CLOSED : Math.max(takes, 1));
            boolean hides = Tile.solid[id] && Tile.lightEmission[id] == 0;
            FLAGS[id] = (byte)((hides ? HIDES : 0) | (Tile.transculent[id] ? 0 : WALLS));
        }

        this.worldTexture = createTexture(GL46C.GL_RGBA8);
        this.dynamicTexture = createTexture(GL46C.GL_R8);
        this.fallingTexture = createTexture(GL46C.GL_RGBA8);
        this.forget();
    }

    private static int createTexture(int format) {
        int texture = GL46C.glCreateTextures(GL46C.GL_TEXTURE_3D);
        GL46C.glTextureStorage3D(texture, 1, format, SIZE, HEIGHT, SIZE);
        GL46C.glTextureParameteri(texture, GL46C.GL_TEXTURE_MIN_FILTER, GL46C.GL_LINEAR);
        GL46C.glTextureParameteri(texture, GL46C.GL_TEXTURE_MAG_FILTER, GL46C.GL_LINEAR);
        GL46C.glTextureParameteri(texture, GL46C.GL_TEXTURE_WRAP_S, GL46C.GL_REPEAT);
        GL46C.glTextureParameteri(texture, GL46C.GL_TEXTURE_WRAP_T, GL46C.GL_CLAMP_TO_EDGE);
        GL46C.glTextureParameteri(texture, GL46C.GL_TEXTURE_WRAP_R, GL46C.GL_REPEAT);
        return texture;
    }

    /** Starts over for another level, or none: every chunk is read again. */
    public void setLevel(Level level) {
        this.level = level;
        this.forget();
    }

    private void forget() {
        Arrays.fill(this.slotX, Integer.MIN_VALUE);
        Arrays.fill(this.slotZ, Integer.MIN_VALUE);
        Arrays.fill(this.slotRead, false);
        Arrays.fill(this.slotDirty, 0);
        Arrays.fill(this.costs, CLOSED);
        for (int i = 0; i < this.litCount; i++) {
            this.dynamic[this.lit[i]] = 0;
        }

        this.litCount = 0;
        this.lastLightCount = 0;
        this.lightsStale = true;
        Arrays.fill(this.dynamicDirty, false);
        this.fallingBricks.clear();
        this.lastFallingBricks.clear();
        GL46C.glClearTexImage(this.worldTexture, 0, GL46C.GL_RGBA, GL46C.GL_UNSIGNED_BYTE, (ByteBuffer)null);
        GL46C.glClearTexImage(this.dynamicTexture, 0, GL46C.GL_RED, GL46C.GL_UNSIGNED_BYTE, (ByteBuffer)null);
        GL46C.glClearTexImage(this.fallingTexture, 0, GL46C.GL_RGBA, GL46C.GL_UNSIGNED_BYTE, (ByteBuffer)null);
    }

    /** Blocks from x0, y0, z0 to x1, y1, z1 changed, or their light did: their sections are read again. */
    public void blocksChanged(int x0, int y0, int z0, int x1, int y1, int z1) {
        int s0 = Math.max(y0 >> 4, 0);
        int s1 = Math.min(y1 >> 4, SECTIONS - 1);
        int cx0 = Math.max(x0 >> 4, this.windowX >> 4);
        int cx1 = Math.min(x1 >> 4, (this.windowX >> 4) + CHUNKS - 1);
        int cz0 = Math.max(z0 >> 4, this.windowZ >> 4);
        int cz1 = Math.min(z1 >> 4, (this.windowZ >> 4) + CHUNKS - 1);
        if (s0 > s1) {
            return;
        }

        int sections = (2 << s1) - (1 << s0);
        for (int cz = cz0; cz <= cz1; cz++) {
            for (int cx = cx0; cx <= cx1; cx++) {
                int slot = (cz & 15) << 4 | cx & 15;
                if (this.slotX[slot] == cx && this.slotZ[slot] == cz) {
                    this.slotDirty[slot] |= sections;
                }
            }
        }
    }

    /**
     * Brings the grid up to date for the frame about to be drawn, round the camera at x, y, z, and tells the shaders
     * where it is: the chunks that came into the grid or changed, then the moving lights.
     */
    public void update(Level level, double x, double y, double z, float a) {
        if (level != this.level) {
            this.setLevel(level);
        }

        if (level == null) {
            return;
        }

        long start = System.nanoTime();
        this.sky = !level.dimension.hasCeiling;
        int cx = Mth.floor(x) >> 4;
        int cz = Mth.floor(z) >> 4;
        this.windowX = (cx - CHUNKS / 2) * 16;
        this.windowZ = (cz - CHUNKS / 2) * 16;
        this.sectionsRead = 0;
        this.fill(level, cx, cz);
        this.moveFallingBlocks(level, x, z, a);
        this.moveLights(level, x, y, z, a);
        float px = (float)(x - Math.floor(x / SIZE) * SIZE);
        float pz = (float)(z - Math.floor(z / SIZE) * SIZE);
        RenderSystem.frame().set(FrameUniforms.VOLUME, px, (float)y, pz, 1.0F);
        RenderSystem.bindTexture(WORLD_UNIT, this.worldTexture);
        RenderSystem.bindTexture(DYNAMIC_UNIT, this.dynamicTexture);
        RenderSystem.bindTexture(FALLING_UNIT, this.fallingTexture);
        this.cpuTime += ((System.nanoTime() - start) / 1.0E6F - this.cpuTime) * 0.05F;
    }

    /** A line for the debug screen: what the grid costs. */
    public String gatherStats() {
        return String.format(Locale.ROOT, "L: %d lights, %d sections read, %.2f ms cpu", this.lastLightCount, this.sectionsRead, this.cpuTime);
    }

    // ---------------------------------------------------------------- the world's blocks and light

    /**
     * Reads into the grid the chunks that came into it and the sections that changed, nearest the camera first, for as
     * long as the frame allows.
     */
    private void fill(Level level, int cx, int cz) {
        ChunkSource source = level.getChunkSource();
        long deadline = System.nanoTime() + FILL_BUDGET;
        boolean any = false;
        for (int place : ORDER) {
            int x = cx + (place >> 8) - CHUNKS / 2;
            int z = cz + (place & 0xFF) - CHUNKS / 2;
            int slot = (z & 15) << 4 | x & 15;
            if (this.slotX[slot] != x || this.slotZ[slot] != z) {
                this.slotX[slot] = x;
                this.slotZ[slot] = z;
                this.slotRead[slot] = false;
                this.slotDirty[slot] = (1 << SECTIONS) - 1;
            } else if (!this.slotRead[slot] && this.slotDirty[slot] == 0 && source.hasChunk(x, z)) {
                // A chunk that was not there to read has come since.
                LevelChunk chunk = level.getChunk(x, z);
                if (chunk != null && chunk.blocks != null) {
                    this.slotDirty[slot] = (1 << SECTIONS) - 1;
                }
            }

            if (this.slotDirty[slot] != 0 && (!any || System.nanoTime() < deadline)) {
                this.readChunk(level, source, slot, x, z);
                any = true;
            }
        }
    }

    private void readChunk(Level level, ChunkSource source, int slot, int x, int z) {
        LevelChunk chunk = source.hasChunk(x, z) ? level.getChunk(x, z) : null;
        boolean read = chunk != null && chunk.blocks != null && chunk.skyLight != null && chunk.blockLight != null;
        byte[] blocks = read ? chunk.blocks : null;
        byte[] skyLight = read ? chunk.skyLight.data : null;
        byte[] blockLight = read ? chunk.blockLight.data : null;
        this.slotRead[slot] = read;
        int sections = this.slotDirty[slot];
        this.slotDirty[slot] = 0;
        int tx = (x & 15) << 4;
        int tz = (z & 15) << 4;
        for (int s = 0; s < SECTIONS; s++) {
            if ((sections >> s & 1) == 0) {
                continue;
            }

            ByteBuffer out = this.worldStaging;
            out.clear();
            for (int lz = 0; lz < 16; lz++) {
                for (int ly = 0; ly < 16; ly++) {
                    int y = s << 4 | ly;
                    int cell = (tz | lz) << 15 | y << 8 | tx;
                    for (int lx = 0; lx < 16; lx++) {
                        if (!read) {
                            // Nothing to go by: closed to the moving lights, and left out of the shaders' blends.
                            this.costs[cell + lx] = CLOSED;
                            out.putInt(0);
                            continue;
                        }

                        // The chunk keeps its blocks by x, z, y, and its light likewise, two cells a byte.
                        int pos = lx << 11 | lz << 7 | y;
                        int id = blocks[pos] & 0xFF;
                        byte cost = COST[id];
                        this.costs[cell + lx] = cost;
                        if (cost == CLOSED) {
                            out.put((byte)0).put((byte)0).put((byte)0).put(FLAGS[id]);
                        } else {
                            int shift = (pos & 1) << 2;
                            int sky = this.sky ? skyLight[pos >> 1] >> shift & 15 : 0;
                            int block = blockLight[pos >> 1] >> shift & 15;
                            out.put((byte)(sky * 17)).put((byte)(block * 17)).put((byte)-1).put(FLAGS[id]);
                        }
                    }
                }
            }

            out.flip();
            GL46C.glTextureSubImage3D(this.worldTexture, 0, tx, s << 4, tz, 16, 16, 16, GL46C.GL_RGBA, GL46C.GL_UNSIGNED_BYTE, out);
            this.sectionsRead++;
        }

        // The moving lights spread through these cells, which may have opened or closed.
        this.lightsStale = true;
    }

    // ---------------------------------------------------------------- the moving lights

    /** Spreads the moving lights into the cells round them again, if any of them moved or the blocks round them changed. */
    private void moveLights(Level level, double x, double y, double z, float a) {
        int count = this.sources.collect(level, a, x, y, z, LIGHT_REACH, LIGHT_FADE, MAX_LIGHTS, this.lights);
        // The falling blocks shade the moving lights as blocks do: while any fall, or just landed, it is spread again.
        boolean moved = this.lightsStale || count != this.lastLightCount || count > 0 && this.fallingLight.changed();
        for (int i = 0; i < count * LightSources.STRIDE; i++) {
            // Where a light is to a 64th of a block, how bright to a 16th of a level.
            long rounded = Math.round(this.lights[i] * ((i & 3) == 3 ? 16.0 : 64.0));
            moved |= rounded != this.lastLights[i];
            this.lastLights[i] = rounded;
        }

        this.lastLightCount = count;
        this.lightsStale = false;
        if (!moved) {
            return;
        }

        // Take the light away from where it was, then spread it from where the lights are now.
        for (int i = 0; i < this.litCount; i++) {
            int cell = this.lit[i];
            this.dynamic[cell] = 0;
            this.dynamicDirty[brickOf(cell)] = true;
        }

        this.litCount = 0;
        this.fallingShade = this.fallingLight.resultCount() > 0;
        for (int i = 0; i < count; i++) {
            this.seed(this.lights[i * 4], this.lights[i * 4 + 1], this.lights[i * 4 + 2], this.lights[i * 4 + 3]);
        }

        this.spread();
        for (int b = 0; b < BRICKS; b++) {
            if (this.dynamicDirty[b]) {
                this.dynamicDirty[b] = false;
                this.sendDynamic(b);
            }
        }
    }

    /**
     * Lights the eight cells round a light: each by the light's level less its distance from the light's place, along
     * the blocks' rows as block light goes, so the light moves smoothly between cells rather than jumping a block at a
     * time.
     */
    private void seed(float x, float y, float z, float level) {
        int x0 = Mth.floor(x - 0.5F);
        int y0 = Mth.floor(y - 0.5F);
        int z0 = Mth.floor(z - 0.5F);
        for (int dy = 0; dy < 2; dy++) {
            int cy = y0 + dy;
            if (cy < 0 || cy >= HEIGHT) {
                continue;
            }

            for (int dz = 0; dz < 2; dz++) {
                for (int dx = 0; dx < 2; dx++) {
                    int cx = x0 + dx;
                    int cz = z0 + dz;
                    float distance = Math.abs(x - cx - 0.5F) + Math.abs(y - cy - 0.5F) + Math.abs(z - cz - 0.5F);
                    int value = Math.round((level - distance) * 16.0F);
                    int cell = (cz & SIZE - 1) << 15 | cy << 8 | cx & SIZE - 1;
                    if (value > 0 && this.costs[cell] != CLOSED) {
                        this.raise(cell, value);
                    }
                }
            }
        }
    }

    /**
     * Spreads the light outward from the brightest cells down: each open cell beside a lit one gets its light less what
     * the cell takes, at least a level, unless it has more already. A cell is spread from once, at its brightest.
     */
    private void spread() {
        for (int v = 240; v > 16; v--) {
            int[] cells = this.queue[v];
            for (int i = 0; i < this.queued[v]; i++) {
                int cell = cells[i];
                if ((this.dynamic[cell] & 0xFF) != v) {
                    continue;
                }

                int y = cell >> 8 & HEIGHT - 1;
                this.spreadTo(cell & ~(SIZE - 1) | cell + 1 & SIZE - 1, v);
                this.spreadTo(cell & ~(SIZE - 1) | cell - 1 & SIZE - 1, v);
                if (y < HEIGHT - 1) {
                    this.spreadTo(cell + 256, v);
                }

                if (y > 0) {
                    this.spreadTo(cell - 256, v);
                }

                this.spreadTo(cell + (1 << 15) & CELLS - 1, v);
                this.spreadTo(cell - (1 << 15) & CELLS - 1, v);
            }

            this.queued[v] = 0;
        }

        for (int v = 0; v <= 16; v++) {
            this.queued[v] = 0;
        }
    }

    private void spreadTo(int cell, int from) {
        int takes = this.costs[cell];
        if (takes != CLOSED) {
            int cost = takes * 16;
            if (this.fallingShade) {
                // A cell the falling blocks fill takes all the light, as a block does; one they fill partly, a share.
                cost += (256 - this.fallingLight.openShare(cell)) * (240 - cost) >> 8;
            }

            this.raise(cell, from - cost);
        }
    }

    private void raise(int cell, int value) {
        if (value <= (this.dynamic[cell] & 0xFF)) {
            return;
        }

        if (this.dynamic[cell] == 0) {
            if (this.litCount == this.lit.length) {
                this.lit = Arrays.copyOf(this.lit, this.lit.length * 2);
            }

            this.lit[this.litCount++] = cell;
            this.dynamicDirty[brickOf(cell)] = true;
        }

        this.dynamic[cell] = (byte)value;
        int[] cells = this.queue[value];
        if (cells == null) {
            cells = this.queue[value] = new int[64];
        } else if (this.queued[value] == cells.length) {
            cells = this.queue[value] = Arrays.copyOf(cells, cells.length * 2);
        }

        cells[this.queued[value]++] = cell;
    }

    // ---------------------------------------------------------------- the falling blocks

    /**
     * Works out the light round the falling blocks where they are drawn this frame, as the game's light engine would have
     * it with them blocks there (see {@link FallingLight}), for core.vsh to light the world's blocks and everything else
     * round them by: then nothing changes as a block goes over to falling and back, and as it falls its shade goes
     * smoothly with it, sky light, block light and the shade of the corners round it alike.
     */
    private void moveFallingBlocks(Level level, double camX, double camZ, float a) {
        HashSet<Integer> last = this.fallingBricks;
        this.fallingBricks = this.lastFallingBricks;
        this.lastFallingBricks = last;
        this.fallingBricks.clear();
        this.fallingCamX = camX;
        this.fallingCamZ = camZ;
        this.fallingLight.update(level, this.sky, camX, camZ, a, FALLING_REACH);
        if (!this.fallingLight.changed()) {
            return;
        }

        int count = this.fallingLight.resultCount();
        for (int i = 0; i < count; i++) {
            this.fallingBricks.add(brickOf(this.fallingLight.resultCell(i)));
        }

        for (Integer b : this.fallingBricks) {
            this.sendFalling(b);
        }

        for (Integer b : last) {
            if (!this.fallingBricks.contains(b)) {
                this.sendFalling(b);
            }
        }
    }

    /** Whether a block stops light: the falling blocks keep the sky light from the open places under them down to one. */
    public static boolean stopsLight(int id) {
        return COST[id] == CLOSED;
    }

    /** The block light a block takes, as the game's light engine has it: 1 (air) to 15 (closed). */
    static int cost(int id) {
        return COST[id];
    }

    /** The cell the block at x, y, z is in. */
    static int cellOf(int x, int y, int z) {
        return (z & SIZE - 1) << 15 | y << 8 | x & SIZE - 1;
    }

    /**
     * The light at x, y, z, given as the world has it, with the falling blocks this frame as blocks where they are, in the
     * part of the place they leave open: for a falling block to be lit as the block it was and will be is.
     */
    public int fallingLightAt(int x, int y, int z, int light) {
        if (Math.abs(x + 0.5 - this.fallingCamX) > FALLING_REACH || Math.abs(z + 0.5 - this.fallingCamZ) > FALLING_REACH) {
            return light;
        }

        return this.fallingLight.lightAt(x, y, z, light);
    }

    /**
     * Sends a brick of the falling blocks' grid to the graphics card: in each cell, how much less sky light and block
     * light they leave it and how much of it they fill, and nothing elsewhere.
     */
    private void sendFalling(int b) {
        ByteBuffer out = this.fallingStaging;
        out.clear();
        MemoryUtil.memSet(out, 0);
        int count = this.fallingLight.resultCount();
        for (int i = 0; i < count; i++) {
            int cell = this.fallingLight.resultCell(i);
            if (brickOf(cell) == b) {
                int at = ((cell >> 15 & 15) << 8 | (cell >> 8 & 15) << 4 | cell & 15) * 4;
                int texel = this.fallingLight.resultTexel(i);
                out.put(at, (byte)texel).put(at + 1, (byte)(texel >> 8)).put(at + 2, (byte)(texel >> 16));
            }
        }

        GL46C.glTextureSubImage3D(this.fallingTexture, 0, (b & 15) << 4, (b >> 4 & 7) << 4, (b >> 7) << 4, 16, 16, 16, GL46C.GL_RGBA, GL46C.GL_UNSIGNED_BYTE, out);
    }

    private static int brickOf(int cell) {
        return cell >> 19 << 7 | (cell >> 12 & 7) << 4 | (cell & SIZE - 1) >> 4;
    }

    /** Sends a brick of the moving light to the graphics card. */
    private void sendDynamic(int b) {
        int bx = (b & 15) << 4;
        int by = (b >> 4 & 7) << 4;
        int bz = (b >> 7) << 4;
        ByteBuffer out = this.dynamicStaging;
        out.clear();
        for (int lz = 0; lz < 16; lz++) {
            for (int ly = 0; ly < 16; ly++) {
                out.put(this.dynamic, (bz | lz) << 15 | (by | ly) << 8 | bx, 16);
            }
        }

        out.flip();
        GL46C.glTextureSubImage3D(this.dynamicTexture, 0, bx, by, bz, 16, 16, 16, GL46C.GL_RED, GL46C.GL_UNSIGNED_BYTE, out);
    }
}
