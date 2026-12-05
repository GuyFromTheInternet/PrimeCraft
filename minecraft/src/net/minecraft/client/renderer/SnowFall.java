package net.minecraft.client.renderer;

import java.nio.ByteBuffer;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.Map;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.client.renderer.gpu.Shader;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LightLayer;
import net.minecraft.world.level.biome.Biome;
import org.lwjgl.opengl.GL46C;
import org.lwjgl.system.MemoryUtil;
import util.Mth;

/**
 * Falling snow, flake by flake, drawn by the graphics card (shaders/weather/snow.vsh): tens of thousands of flakes in two
 * boxes round the camera, a small one thick with flakes near the eye and a larger, sparser one out to some thirty blocks,
 * beyond which the fog stands for the snow. The boxes wrap round as the camera moves, so the flakes lie still in the
 * world as it walks through them. Each flake is made up from its number alone; all this class keeps is how far the
 * flakes have fallen and turned, kind by kind, and how far the wind has carried them, moved on each frame, and a map of
 * the columns round the camera: how high the snow falls there and whether it snows there at all.
 */
final class SnowFall {
    /** How many kinds of flake there are, each falling and turning at its own pace. */
    private static final int KINDS = 16;
    /** How fast each kind falls, in blocks a tick: about a block a second, as real snow does. */
    private static final float[] FALL = new float[KINDS];
    /** How fast each kind goes round in its flutter, in radians a tick, some one way and some the other. */
    private static final float[] TURN = new float[KINDS];
    /** How fast the air's eddies move on, in radians a tick, in a light wind (quicker in a strong one). */
    private static final float[] EDDY = {0.011F, 0.017F, 0.007F};
    /** The boxes the flakes wrap round in, in blocks, and how many flakes each holds with Fancy graphics (half with Fast). */
    private static final float[][] BOXES = {{24.0F, 20.0F, 24.0F}, {64.0F, 36.0F, 64.0F}};
    private static final int[] FLAKES = {24576, 32768};
    /**
     * Where the falls and the drift wrap round, a whole number of every box's height and width, so that wrapping them
     * moves no flake.
     */
    private static final double FALL_WRAP = 180.0;
    private static final double DRIFT_WRAP = 192.0;
    /** The map of columns round the camera: COLUMNS by COLUMNS, by x and z & 63, read on this texture unit. */
    private static final int COLUMNS = 64;
    private static final int COLUMNS_UNIT = 7;
    /** How many columns are looked at again each tick, in turn, for blocks put down or taken away. */
    private static final int REFRESH = 128;
    /** How many columns the camera has moved over to are looked at in a tick at most. */
    private static final int NEW_COLUMNS = 1024;
    private static final long NONE = Long.MIN_VALUE;

    static {
        for (int k = 0; k < KINDS; k++) {
            FALL[k] = 0.036F + 0.028F * k / (KINDS - 1);
            float turn = 0.05F + 0.1F * ((k * 7) % KINDS) / (KINDS - 1);
            TURN[k] = (k & 1) == 0 ? turn : -turn;
        }
    }

    private Shader shader;
    private int vertexArray;
    private int columnTexture;
    /** For each column of the map: two bytes, how high the snow falls there and 255 if it snows there. */
    private ByteBuffer columns;
    /** Which column of the world each one of the map holds, or NONE. */
    private final long[] held = new long[COLUMNS * COLUMNS];
    private boolean columnsChanged;
    /** How many columns of the map it snows in. */
    private int snowyColumns;
    private int refreshAt;
    /** Whether it snows in each column of the chunks looked at lately, by chunk: the biomes never change. */
    private final Map<Long, boolean[]> snowyChunks = new LinkedHashMap<Long, boolean[]>(64, 0.75F, true) {
        @Override
        protected boolean removeEldestEntry(Map.Entry<Long, boolean[]> eldest) {
            return this.size() > 64;
        }
    };
    private Level level;

    private final double[] fallen = new double[KINDS];
    private final double[] turned = new double[KINDS];
    private final double[] eddies = new double[3];
    private double carriedX;
    private double carriedZ;
    private double lastTime = Double.NaN;
    private final float[] fallenNow = new float[KINDS];
    private final float[] turnedNow = new float[KINDS];
    private final float[] fog = new float[7];

    SnowFall() {
        Arrays.fill(this.held, NONE);
    }

    /**
     * Brings the map of columns up to date round the camera at x, z: first those it has moved over to, then a few more
     * in turn. Nothing is looked at while nothing falls.
     */
    void tick(Level level, double x, double z) {
        if (level != this.level) {
            this.level = level;
            Arrays.fill(this.held, NONE);
            this.snowyChunks.clear();
            this.snowyColumns = 0;
            if (this.columns != null) {
                MemoryUtil.memSet(this.columns, 0);
                this.columnsChanged = true;
            }
        }

        if (level == null || level.getRainLevel(1.0F) <= 0.0F) {
            return;
        }

        if (this.columns == null) {
            this.columns = MemoryUtil.memCalloc(COLUMNS * COLUMNS * 2);
        }

        int x0 = Mth.floor(x) - COLUMNS / 2;
        int z0 = Mth.floor(z) - COLUMNS / 2;
        int moved = 0;
        for (int t = 0; t < COLUMNS * COLUMNS && moved < NEW_COLUMNS; t++) {
            int wx = x0 + ((t & COLUMNS - 1) - x0 & COLUMNS - 1);
            int wz = z0 + ((t >> 6) - z0 & COLUMNS - 1);
            if (this.held[t] != key(wx, wz)) {
                this.look(level, t, wx, wz);
                moved++;
            }
        }

        for (int n = 0; n < REFRESH; n++) {
            int t = this.refreshAt;
            this.refreshAt = t + 1 & COLUMNS * COLUMNS - 1;
            this.look(level, t, x0 + ((t & COLUMNS - 1) - x0 & COLUMNS - 1), z0 + ((t >> 6) - z0 & COLUMNS - 1));
        }
    }

    /** Looks at the column of the world at wx, wz for the map's column t: how high the snow falls there, and if it does. */
    private void look(Level level, int t, int wx, int wz) {
        int top = 0;
        boolean snowy = false;
        if (level.hasChunkAt(wx, 64, wz)) {
            top = Math.max(level.getTopSolidBlock(wx, wz), 0);
            snowy = this.snowyAt(level, wx, wz);
            this.held[t] = key(wx, wz);
        } else {
            // Not there yet: no snow, and looked at again until it is.
            this.held[t] = NONE;
        }

        byte height = (byte)Math.min(top, 255);
        byte falls = (byte)(snowy ? 255 : 0);
        int at = t * 2;
        if (this.columns.get(at) != height || this.columns.get(at + 1) != falls) {
            this.snowyColumns += (snowy ? 1 : 0) - (this.columns.get(at + 1) != 0 ? 1 : 0);
            this.columns.put(at, height);
            this.columns.put(at + 1, falls);
            this.columnsChanged = true;
        }
    }

    private boolean snowyAt(Level level, int x, int z) {
        long chunk = key(x >> 4, z >> 4);
        boolean[] snowy = this.snowyChunks.get(chunk);
        if (snowy == null) {
            Biome[] biomes = level.getBiomeSource().getBiomeBlock(x & ~15, z & ~15, 16, 16);
            snowy = new boolean[256];
            for (int i = 0; i < 256; i++) {
                snowy[i] = biomes[i].isSnowCovered();
            }

            this.snowyChunks.put(chunk, snowy);
        }

        return snowy[(x & 15) * 16 + (z & 15)];
    }

    private static long key(int x, int z) {
        return (long)x << 32 | z & 0xFFFFFFFFL;
    }

    /**
     * Moves the snow on to this frame and draws it round the camera at x, y, z, as much of it as falls (amount, 0 to 1):
     * after the world, before the rain, with the depth test on and nothing written to depth.
     */
    void render(Level level, Atmosphere atm, double x, double y, double z, float a, float amount, boolean fancy) {
        double time = level.getTickTime() + a;
        double dt = time - this.lastTime;
        if (!(dt >= 0.0 && dt <= 40.0)) {
            // The first frame, or the clock set: nothing moves.
            dt = 0.0;
        }

        this.lastTime = time;
        float strength = atm.air.strength();
        float gust = atm.air.gustAt(x, z, a);
        this.carriedX = (this.carriedX + atm.windX * Wind.SPEED * gust * dt) % DRIFT_WRAP;
        this.carriedZ = (this.carriedZ + atm.windZ * Wind.SPEED * gust * dt) % DRIFT_WRAP;
        for (int k = 0; k < KINDS; k++) {
            this.fallen[k] = (this.fallen[k] + FALL[k] * dt) % FALL_WRAP;
            this.turned[k] = (this.turned[k] + TURN[k] * dt) % (Math.PI * 2.0);
            this.turnedNow[k] = (float)this.turned[k];
        }

        for (int j = 0; j < 3; j++) {
            this.eddies[j] = (this.eddies[j] + EDDY[j] * (0.5F + strength) * dt) % (Math.PI * 2.0);
        }

        if (amount <= 0.0F || this.snowyColumns == 0 || this.columns == null) {
            return;
        }

        if (this.shader == null) {
            this.shader = Shader.load("snow", "weather/snow.vsh", null, "weather/snow.fsh");
            this.vertexArray = GL46C.glCreateVertexArrays();
            this.columnTexture = GL46C.glCreateTextures(GL46C.GL_TEXTURE_2D);
            GL46C.glTextureStorage2D(this.columnTexture, 1, GL46C.GL_RG8, COLUMNS, COLUMNS);
            GL46C.glTextureParameteri(this.columnTexture, GL46C.GL_TEXTURE_MIN_FILTER, GL46C.GL_NEAREST);
            GL46C.glTextureParameteri(this.columnTexture, GL46C.GL_TEXTURE_MAG_FILTER, GL46C.GL_NEAREST);
            this.columnsChanged = true;
        }

        if (this.columnsChanged) {
            this.columnsChanged = false;
            this.columns.clear();
            GL46C.glTextureSubImage2D(this.columnTexture, 0, 0, 0, COLUMNS, COLUMNS, GL46C.GL_RG, GL46C.GL_UNSIGNED_BYTE, this.columns);
        }

        Shader s = this.shader;
        s.use();
        s.setMat4("uModelView", RenderSystem.getModelView());
        s.setMat4("uProjection", RenderSystem.getProjection());
        RenderSystem.getFog(this.fog);
        s.setVec4("uFog", this.fog[0], this.fog[1], this.fog[2], this.fog[3]);
        s.setVec3("uFogColor", this.fog[4], this.fog[5], this.fog[6]);
        s.setVec4("uEddies", (float)this.eddies[0], (float)this.eddies[1], (float)this.eddies[2], 0.25F + 1.1F * strength * gust);
        GL46C.glUniform1fv(s.location("uTurned"), this.turnedNow);
        int bx = Mth.floor(x);
        int bz = Mth.floor(z);
        GL46C.glUniform2i(s.location("uColumn"), bx & COLUMNS - 1, bz & COLUMNS - 1);
        s.setVec3("uCameraAt", (float)(x - bx), (float)y, (float)(z - bz));
        int by = Mth.floor(y);
        s.setVec2("uLightHere", level.getBrightness(LightLayer.Sky, bx, by, bz), level.getBrightness(LightLayer.Block, bx, by, bz));
        RenderSystem.bindTexture(COLUMNS_UNIT, this.columnTexture);
        RenderSystem.bindVertexArray(this.vertexArray);
        RenderSystem.enableBlend();
        RenderSystem.blendFunc(GL46C.GL_ONE, GL46C.GL_ONE_MINUS_SRC_ALPHA);
        RenderSystem.depthMask(false);
        int first = 0;
        for (int b = 0; b < BOXES.length; b++) {
            float[] box = BOXES[b];
            int count = fancy ? FLAKES[b] : FLAKES[b] / 2;
            s.setVec4("uBox", box[0], box[1], box[2], amount);
            s.setVec4("uBoxCamera", (float)wrap(x, box[0]), (float)wrap(y, box[1]), (float)wrap(z, box[2]), first);
            s.setVec2("uCarried", (float)wrap(this.carriedX, box[0]), (float)wrap(this.carriedZ, box[2]));
            for (int k = 0; k < KINDS; k++) {
                this.fallenNow[k] = (float)wrap(this.fallen[k], box[1]);
            }

            GL46C.glUniform1fv(s.location("uFallen"), this.fallenNow);
            GL46C.glDrawArraysInstanced(GL46C.GL_TRIANGLE_STRIP, 0, 4, count);
            first += FLAKES[b];
        }

        RenderSystem.depthMask(true);
        RenderSystem.blendFunc(GL46C.GL_SRC_ALPHA, GL46C.GL_ONE_MINUS_SRC_ALPHA);
    }

    /** v modulo size, 0 to size. */
    private static double wrap(double v, double size) {
        return v - Math.floor(v / size) * size;
    }
}
