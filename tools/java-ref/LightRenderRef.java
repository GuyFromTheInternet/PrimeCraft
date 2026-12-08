import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.nio.ByteBuffer;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Base64;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import net.minecraft.client.CrashReport;
import net.minecraft.client.Minecraft;
import net.minecraft.client.Options;
import net.minecraft.client.renderer.Atmosphere;
import net.minecraft.client.renderer.LevelRenderer;
import net.minecraft.client.renderer.LightVolume;
import net.minecraft.client.renderer.SunShadow;
import net.minecraft.client.renderer.WorldLight;
import net.minecraft.client.renderer.culling.Culler;
import net.minecraft.client.renderer.gpu.FrameUniforms;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.Lightning;
import net.minecraft.world.entity.animal.Pig;
import net.minecraft.world.entity.item.FallingTile;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.world.entity.item.Minecart;
import net.minecraft.world.entity.item.PrimedTnt;
import net.minecraft.world.entity.monster.Creeper;
import net.minecraft.world.entity.monster.Zombie;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.entity.projectile.Fireball;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelListener;
import net.minecraft.world.level.LightLayer;
import net.minecraft.world.level.chunk.ChunkSource;
import net.minecraft.world.level.chunk.EmptyLevelChunk;
import net.minecraft.world.level.chunk.LevelChunk;
import net.minecraft.world.level.dimension.Dimension;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.storage.LevelData;
import net.minecraft.world.level.storage.MemoryLevelStorage;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.phys.AABB;
import org.lwjgl.glfw.GLFW;
import org.lwjgl.opengl.GL;
import org.lwjgl.opengl.GL46C;
import org.lwjgl.system.MemoryUtil;

/**
 * Reference data from the Java PrimeCraft's world light and shadows for WP16's parity tests
 * (crates/render/tests/light_parity.rs): WorldLight, LightSources, LightVolume, FallingLight and SunShadow, run as the
 * game runs them, on a hidden window's OpenGL 4.6 context.
 *
 *   JAVA="C:/Program Files/Java/jdk-25/bin/java.exe"
 *   L=D:/Downoloads/MinecraftMod/libraries/org/lwjgl
 *   CP=D:/Downoloads/MinecraftMod/minecraft/bin
 *   for m in lwjgl lwjgl-glfw lwjgl-opengl; do CP="$CP;$L/$m/3.4.3/$m-3.4.3.jar;$L/$m/3.4.3/$m-3.4.3-natives-windows.jar"; done
 *   "$JAVA" --enable-native-access=ALL-UNNAMED -cp "$CP" tools/java-ref/LightRenderRef.java \
 *       | gzip -9 > crates/render/tests/data/light_ref.txt.gz.new \
 *       && mv crates/render/tests/data/light_ref.txt.gz.new crates/render/tests/data/light_ref.txt.gz
 *
 * The output is a script, as SkyRef's: lines that give the inputs, each followed by lines the Rust test checks. Floats
 * are their bits in hex ("f" and 8 digits), doubles likewise ("d" and 16). Keep this file ASCII.
 *
 * - "light ...": the world light (WorldLight.update and colorAt) for an atmosphere prepared over days, nights, rain,
 *   thunder, moon phases and the Nether, with the Brightness option and the camera under water and in lava. Each gives
 *   the atmosphere's values update reads, then what update wrote into the frame, then colours at sky and block levels.
 * - "scene ...": a world of 6 x 6 chunks (blocks, data and the light b1.7.3's LightUpdate settles to, base64), then
 *   frames of the light volume, each updated until every section due is read (the volume reads for 1.5 ms a frame;
 *   the Rust test, for as long as it takes): the entities as they are (the inputs LightSources and FallingLight read), the edits
 *   to the world with the boxes the level renderer was told of, and what the volume made: its moving lights, its frame
 *   uniform, hashes of its costs and moving light, every brick of its three textures read back from the graphics card
 *   (FNV-1a of the brick's texels, x fastest, as they are sent), and the falling blocks' light.
 * - "shadow ...": SunShadow.render's fitting through a moving camera and a turning sun: the box, the anchor, the frame's
 *   shadow matrix and info, and which of a set of boxes it would draw.
 */
public class LightRenderRef {
    static final StringBuilder out = new StringBuilder();
    static sun.misc.Unsafe unsafe;
    static java.io.PrintStream real;

    public static void main(String[] args) throws Exception {
        java.util.Locale.setDefault(java.util.Locale.ROOT);
        real = System.out;
        System.setOut(new java.io.PrintStream(java.io.OutputStream.nullOutputStream()));
        Field theUnsafe = sun.misc.Unsafe.class.getDeclaredField("theUnsafe");
        theUnsafe.setAccessible(true);
        unsafe = (sun.misc.Unsafe)theUnsafe.get(null);
        Tile.tiles[1].getClass();
        Item.items[256].getClass();
        registerIcons();
        openGl();
        RenderSystem.init();

        worldLight();
        flush();
        scene(false);
        flush();
        scene(true);
        flush();
        shadow();
        flush();
        GLFW.glfwTerminate();
    }

    static void flush() {
        real.print(out);
        real.flush();
        out.setLength(0);
    }

    /** A hidden window with an OpenGL 4.6 core context, current on this thread. */
    static void openGl() {
        if (!GLFW.glfwInit()) {
            throw new IllegalStateException("GLFW did not start");
        }

        GLFW.glfwDefaultWindowHints();
        GLFW.glfwWindowHint(GLFW.GLFW_VISIBLE, GLFW.GLFW_FALSE);
        GLFW.glfwWindowHint(GLFW.GLFW_CONTEXT_VERSION_MAJOR, 4);
        GLFW.glfwWindowHint(GLFW.GLFW_CONTEXT_VERSION_MINOR, 6);
        GLFW.glfwWindowHint(GLFW.GLFW_OPENGL_PROFILE, GLFW.GLFW_OPENGL_CORE_PROFILE);
        long window = GLFW.glfwCreateWindow(64, 64, "LightRenderRef", 0L, 0L);
        if (window == 0L) {
            throw new IllegalStateException("no OpenGL 4.6 window");
        }

        GLFW.glfwMakeContextCurrent(window);
        GL.createCapabilities();
    }

    // ------------------------------------------------------------------------------------------------ printing

    static String f(float v) {
        return String.format("f%08x", Float.floatToRawIntBits(v));
    }

    static String d(double v) {
        return String.format("d%016x", Double.doubleToRawLongBits(v));
    }

    static void line(Object... parts) {
        for (int i = 0; i < parts.length; i++) {
            if (i > 0) {
                out.append(' ');
            }

            Object p = parts[i];
            if (p instanceof Float) {
                out.append(f((Float)p));
            } else if (p instanceof Double) {
                out.append(d((Double)p));
            } else if (p instanceof float[]) {
                float[] a = (float[])p;
                for (int k = 0; k < a.length; k++) {
                    out.append(k > 0 ? " " : "").append(f(a[k]));
                }
            } else if (p instanceof Boolean) {
                out.append((Boolean)p ? 1 : 0);
            } else {
                out.append(p);
            }
        }

        out.append('\n');
    }

    /** FNV-1a, 64 bits, of bytes from..to. */
    static long fnv(byte[] bytes, int from, int to) {
        long h = 0xcbf29ce484222325L;
        for (int i = from; i < to; i++) {
            h ^= bytes[i] & 0xFF;
            h *= 0x100000001b3L;
        }

        return h;
    }

    static String hex(long h) {
        return Long.toUnsignedString(h, 16);
    }

    static Field field(Class<?> owner, String name) throws Exception {
        Field field = owner.getDeclaredField(name);
        field.setAccessible(true);
        return field;
    }

    static Object get(Object target, Class<?> owner, String name) throws Exception {
        return field(owner, name).get(target);
    }

    static void set(Object target, Class<?> owner, String name, Object value) throws Exception {
        field(owner, name).set(target, value);
    }

    static Object call(Object target, Class<?> owner, String name, Class<?>[] types, Object... args) throws Exception {
        Method m = owner.getDeclaredMethod(name, types);
        m.setAccessible(true);
        return m.invoke(target, args);
    }

    static float[] frameData() throws Exception {
        return (float[])get(RenderSystem.frame(), FrameUniforms.class, "data");
    }

    // ------------------------------------------------------------------------------------------------ the world light

    static FakeMc mc;
    static FakeLevel skyLevel;
    static LevelData levelData;
    static FakeCamera camera;
    static Atmosphere atm;
    static WorldLight worldLight;

    static void skyWorld(int dimension, long seed) throws Exception {
        skyLevel = (FakeLevel)unsafe.allocateInstance(FakeLevel.class);
        levelData = (LevelData)unsafe.allocateInstance(LevelData.class);
        set(levelData, LevelData.class, "seed", seed);
        set(skyLevel, Level.class, "levelData", levelData);
        skyLevel.fixedDayTime = -1L;
        skyLevel.dayTimeSpeed = 1;
        Dimension dim = Dimension.getNew(dimension);
        set(skyLevel, Level.class, "dimension", dim);
        dim.init(skyLevel);
        FakeLevel.light = 15 << 20;
        mc.level = skyLevel;
        atm.settle();
    }

    static void weather(float rain, float thunder) throws Exception {
        set(skyLevel, Level.class, "oRainLevel", rain);
        set(skyLevel, Level.class, "rainLevel", rain);
        set(skyLevel, Level.class, "oThunderLevel", thunder);
        set(skyLevel, Level.class, "thunderLevel", thunder);
    }

    /** The world light for the atmosphere as it is, a frame a partial tick a on, and what it gives. */
    static void lightFrame(String name, float a) throws Exception {
        atm.prepare(a);
        worldLight.update(atm);
        float[] skyLight = atm.skyLight;
        float[] zenith = atm.zenith;
        float flicker = (Float)get(atm, Atmosphere.class, "flicker");
        line("light", name, skyLevel.dimension.hasCeiling, mc.options.gamma, camera.underWater, camera.underLava,
            atm.sunHeight, atm.sunX, atm.sunY, atm.sunZ, atm.moonLight, atm.rain, skyLight, zenith, atm.skyDarken, flicker);
        float[] data = frameData();
        line("frame", Arrays.copyOfRange(data, FrameUniforms.SKY_AMBIENT, FrameUniforms.TINT + 4));
        StringBuilder colors = new StringBuilder("colors");
        for (float sky : new float[]{0.0F, 2.5F, 6.0F, 9.75F, 11.5F, 12.25F, 13.0F, 14.5F, 15.0F}) {
            for (float block : new float[]{0.0F, 1.5F, 7.0F, 11.25F, 14.0F, 15.0F}) {
                for (float c : worldLight.colorAt(sky, block)) {
                    colors.append(' ').append(f(c));
                }
            }
        }

        out.append(colors).append('\n');
        StringBuilder lum = new StringBuilder("luminance");
        for (int light : new int[]{0, 15 << 20 | 15 << 4, 7 << 20, 3 << 4, 12 << 20 | 9 << 4 | 0x8000A, 0x3C3C3C3C}) {
            lum.append(' ').append(f(WorldLight.luminance(light)));
        }

        out.append(lum).append('\n');
    }

    static void worldLight() throws Exception {
        mc = (FakeMc)unsafe.allocateInstance(FakeMc.class);
        Options options = (Options)unsafe.allocateInstance(Options.class);
        options.lightPollution = 1;
        mc.options = options;
        camera = (FakeCamera)unsafe.allocateInstance(FakeCamera.class);
        camera.bbHeight = 1.8F;
        camera.x = 100.5;
        camera.y = 70.0;
        camera.z = -200.5;
        mc.cameraTargetPlayer = camera;
        atm = new Atmosphere(mc);
        worldLight = new WorldLight(mc);
        skyWorld(0, 42L);
        // A day, a sample an hour, clear; the clock held still at each by the harness's time of day.
        for (long t = 0; t < 24000; t += 1000) {
            skyLevel.fixedDayTime = t;
            atm.tick();
            lightFrame("day" + t, t % 3000 == 0 ? 0.0F : 0.37F);
        }

        // The moon through its phases at midnight, and the hour round sunrise and sunset in steps.
        for (int day = 0; day < 8; day++) {
            skyLevel.fixedDayTime = -1L;
            set(levelData, LevelData.class, "time", day * 24000L + 18000L);
            atm.tick();
            lightFrame("moon" + day, 0.5F);
        }

        for (long t : new long[]{11800L, 12100L, 12300L, 12500L, 12700L, 13000L, 22800L, 23100L, 23400L, 23700L, 23950L}) {
            skyLevel.fixedDayTime = t;
            atm.tick();
            lightFrame("dusk" + t, 0.0F);
        }

        // Rain, then rain and thunder, by day and by night.
        for (float[] w : new float[][]{{0.4F, 0.0F}, {1.0F, 0.0F}, {1.0F, 1.0F}}) {
            weather(w[0], w[1]);
            for (long t : new long[]{6000L, 18000L}) {
                skyLevel.fixedDayTime = t;
                atm.tick();
                lightFrame("weather" + w[0] + "_" + w[1] + "_" + t, 0.25F);
            }
        }

        weather(0.0F, 0.0F);
        // The Brightness option, and the camera under water and in lava.
        skyLevel.fixedDayTime = 15000L;
        for (float gamma : new float[]{0.35F, 1.0F}) {
            options.gamma = gamma;
            atm.tick();
            lightFrame("gamma" + gamma, 0.0F);
        }

        options.gamma = 0.0F;
        camera.underWater = true;
        lightFrame("water", 0.0F);
        camera.underWater = false;
        camera.underLava = true;
        lightFrame("lava", 0.0F);
        camera.underLava = false;
        // The Nether.
        skyWorld(-1, 42L);
        for (long t : new long[]{6000L, 18000L}) {
            skyLevel.fixedDayTime = t;
            atm.tick();
            lightFrame("nether" + t, 0.6F);
        }
    }

    // ------------------------------------------------------------------------------------------------ the scene

    static final int CX0 = -3;
    static final int CZ0 = -3;
    static final int CX1 = 2;
    static final int CZ1 = 2;

    static class MapSource implements ChunkSource {
        Level level;
        final Map<Long, LevelChunk> chunks = new HashMap<>();

        static long key(int x, int z) {
            return ((long)x << 32) ^ (z & 0xFFFFFFFFL);
        }

        public boolean hasChunk(int x, int z) {
            return this.chunks.containsKey(key(x, z));
        }

        public LevelChunk getChunk(int x, int z) {
            LevelChunk c = this.chunks.get(key(x, z));
            return c != null ? c : new EmptyLevelChunk(this.level, new byte[32768], x, z);
        }

        public LevelChunk create(int x, int z) {
            return this.getChunk(x, z);
        }

        public void postProcess(ChunkSource parent, int x, int z) {
        }

        public boolean save(boolean force, util.ProgressListener listener) {
            return true;
        }

        public boolean tick() {
            return false;
        }

        public boolean shouldSave() {
            return false;
        }

        public String gatherStats() {
            return "LightRenderRef";
        }
    }

    static MapSource nextSource;

    static class RefLevel extends Level {
        MapSource source;

        RefLevel(int dimension) {
            super(new MemoryLevelStorage(), "ref", Dimension.getNew(dimension), 42L);
            this.random.setSeed(42L);
        }

        protected ChunkSource createChunkSource() {
            this.source = nextSource;
            this.source.level = this;
            return this.source;
        }
    }

    static RefLevel newLevel(int dimension) {
        nextSource = new MapSource();
        return new RefLevel(dimension);
    }

    /** A player that only stands there, holding what it is given. */
    static class RefPlayer extends Player {
        RefPlayer(Level level) {
            super(level);
            this.name = "ref";
        }

        public void prepareForTick() {
        }
    }

    /** The test world's block and data at a place: ground 63 high, a room, a cave, lava, water, a tree, lights. */
    static int[] blockAt(int x, int y, int z) {
        int id = y <= 59 ? 1 : (y <= 62 ? 3 : (y == 63 ? 2 : 0));
        int data = 0;
        if (x >= -4 && x <= 4 && y >= 40 && y <= 46 && z >= 20 && z <= 28) {
            id = 0;
        }

        if (x == 0 && y == 40 && z == 24) {
            return new int[]{50, 5};
        }

        if (x >= -20 && x <= -10 && z >= -20 && z <= -10 && y >= 64 && y <= 70) {
            boolean wall = x == -20 || x == -10 || z == -20 || z == -10 || y == 70;
            id = wall ? 4 : 0;
            if (x == -15 && z == -10 && y <= 65) {
                id = 0;
            }

            if (x == -20 && z == -15 && y == 66) {
                id = 20;
            }

            if (x == -15 && y == 64 && z == -15) {
                return new int[]{50, 5};
            }

            if (x == -19 && y == 66 && z == -12) {
                return new int[]{50, 1};
            }
        }

        if (x >= 4 && x <= 8 && z >= -12 && z <= -8) {
            if (y == 63) {
                id = 11;
            } else if (y == 62) {
                id = 1;
            }
        }

        if (x == 10 && z == 10 && (y == 64 || y == 65)) {
            id = 89;
        }

        if (x == 14 && z == 2 && y == 63) {
            id = 87;
        }

        if (x == 14 && z == 2 && y == 64) {
            id = 51;
        }

        if (x == -6 && y == 64 && z == 6) {
            return new int[]{91, 2};
        }

        if (x == -8 && y == 64 && z == 6) {
            return new int[]{62, 3};
        }

        if (x == 0 && y == 64 && z == 12) {
            return new int[]{76, 5};
        }

        if (x >= 4 && x <= 8 && y >= 67 && y <= 70 && z >= 4 && z <= 8) {
            id = 18;
        }

        if (x == 6 && z == 6 && y >= 64 && y <= 68) {
            id = 17;
        }

        if (x >= -6 && x <= -2 && z >= -14 && z <= -10 && y == 63) {
            id = 9;
        }

        if (x >= 16 && x <= 24 && z >= 16 && z <= 24 && y == 72) {
            id = 44;
        }

        if (x == 20 && z == 20 && y >= 64 && y <= 71) {
            id = 4;
        }

        if (x == 30 && z >= -6 && z <= 6 && y >= 64 && y <= 67) {
            id = 1;
        }

        return new int[]{id, data};
    }

    static void build(RefLevel level) {
        for (int cx = CX0; cx <= CX1; cx++) {
            for (int cz = CZ0; cz <= CZ1; cz++) {
                byte[] blocks = new byte[32768];
                LevelChunk c = new LevelChunk(level, blocks, cx, cz);
                for (int x = 0; x < 16; x++) {
                    for (int z = 0; z < 16; z++) {
                        for (int y = 0; y < 128; y++) {
                            int[] b = blockAt(cx * 16 + x, y, cz * 16 + z);
                            blocks[x << 11 | z << 7 | y] = (byte)b[0];
                            c.data.set(x, y, z, b[1]);
                        }
                    }
                }

                level.source.chunks.put(MapSource.key(cx, cz), c);
            }
        }

        for (LevelChunk c : level.source.chunks.values()) {
            c.recalcHeightmap();
            c.lightLava();
            c.relightFacedLights();
            c.load();
        }

        drain(level);
        settle(level);
    }

    static void drain(Level level) {
        while (level.updateLights()) {
        }
    }

    /** Runs LightUpdate over every column of the world until a pass changes nothing (LightRef.settle). */
    static void settle(RefLevel level) {
        boolean sky = !level.dimension.hasCeiling;
        for (int pass = 1; ; pass++) {
            byte[][] before = snapshot(level);
            for (int x = CX0 * 16; x < CX1 * 16 + 16; x++) {
                for (int z = CZ0 * 16; z < CZ1 * 16 + 16; z++) {
                    if (level.hasChunksAt(x, 0, z, 1)) {
                        if (sky) {
                            level.updateLight(LightLayer.Sky, x, 0, z, x, 127, z);
                        }

                        level.updateLight(LightLayer.Block, x, 0, z, x, 127, z);
                    }
                }

                drain(level);
            }

            if (Arrays.deepEquals(before, snapshot(level))) {
                return;
            }

            if (pass > 50) {
                throw new IllegalStateException("light does not settle");
            }
        }
    }

    static byte[][] snapshot(RefLevel level) {
        List<byte[]> s = new ArrayList<>();
        for (int cx = CX0; cx <= CX1; cx++) {
            for (int cz = CZ0; cz <= CZ1; cz++) {
                LevelChunk c = level.source.chunks.get(MapSource.key(cx, cz));
                s.add(c.blocks.clone());
                s.add(c.data.data.clone());
                s.add(c.skyLight.data.clone());
                s.add(c.blockLight.data.clone());
            }
        }

        return s.toArray(new byte[0][]);
    }

    /** The chunks whose blocks, data or light differ from a snapshot, as chunk lines. */
    static void chunks(RefLevel level, byte[][] before) {
        int i = 0;
        for (int cx = CX0; cx <= CX1; cx++) {
            for (int cz = CZ0; cz <= CZ1; cz++) {
                LevelChunk c = level.source.chunks.get(MapSource.key(cx, cz));
                byte[][] now = {c.blocks, c.data.data, c.skyLight.data, c.blockLight.data};
                boolean same = before != null;
                for (int k = 0; k < 4 && same; k++) {
                    same = Arrays.equals(now[k], before[i * 4 + k]);
                }

                if (!same) {
                    byte[] all = new byte[32768 + 3 * 16384];
                    System.arraycopy(c.blocks, 0, all, 0, 32768);
                    System.arraycopy(c.data.data, 0, all, 32768, 16384);
                    System.arraycopy(c.skyLight.data, 0, all, 49152, 16384);
                    System.arraycopy(c.blockLight.data, 0, all, 65536, 16384);
                    line("chunk", cx, cz, Base64.getEncoder().encodeToString(all));
                }

                i++;
            }
        }
    }

    static final List<Entity> entities = new ArrayList<>();
    static final List<Entity> falling = new ArrayList<>();
    static final List<Entity> torches = new ArrayList<>();

    static void pos(Entity e, double x, double y, double z, double ox, double oy, double oz) {
        e.x = x;
        e.y = y;
        e.z = z;
        e.xOld = ox;
        e.yOld = oy;
        e.zOld = oz;
        e.xo = ox;
        e.yo = oy;
        e.zo = oz;
    }

    /** What LightSources and FallingLight read of an entity, for the Rust test to make the same. */
    static void entityLine(Entity e, boolean global) throws Exception {
        String kind;
        String extra = "";
        if (e instanceof Player) {
            ItemInstance held = ((Player)e).getSelectedItem();
            kind = "Player";
            extra = String.valueOf(held == null ? -1 : held.id);
        } else if (e instanceof ItemEntity) {
            kind = "Item";
            extra = String.valueOf(((ItemEntity)e).item.id);
        } else if (e instanceof Zombie) {
            kind = "Zombie";
        } else if (e instanceof Fireball) {
            kind = "Fireball";
        } else if (e instanceof Lightning) {
            kind = "Lightning";
            extra = String.valueOf(get(e, Lightning.class, "life"));
        } else if (e instanceof PrimedTnt) {
            kind = "PrimedTnt";
            extra = String.valueOf(((PrimedTnt)e).life);
        } else if (e instanceof Creeper) {
            kind = "Creeper";
            extra = get(e, Creeper.class, "swell") + " " + get(e, Creeper.class, "oldSwell");
        } else if (e instanceof Minecart) {
            kind = "Minecart";
            extra = ((Minecart)e).type + " " + ((Minecart)e).fuel;
        } else if (e instanceof FallingTile) {
            kind = "FallingTile";
            extra = String.valueOf(((FallingTile)e).tile);
        } else {
            throw new IllegalStateException("no kind for " + e);
        }

        line("entity", global ? "global" : "level", e.entityId, kind, e.removed, e.onFire, e.x, e.y, e.z, e.xOld, e.yOld,
            e.zOld, e.heightOffset, e.bbHeight, extra);
    }

    static void spawnScene(RefLevel level) {
        entities.clear();
        falling.clear();
        torches.clear();
        RefPlayer player = new RefPlayer(level);
        player.inventory.items[0] = new ItemInstance(Tile.torch);
        player.inventory.selected = 0;
        entities.add(player);
        entities.add(new ItemEntity(level, 0, 0, 0, new ItemInstance(Tile.torch)));
        Zombie zombie = new Zombie(level);
        zombie.onFire = 300;
        entities.add(zombie);
        entities.add(new Fireball(level, 12.5, 70.2, -6.5, 0.1, 0.0, 0.0));
        entities.add(new PrimedTnt(level, 20.5, 64.0, 0.5));
        entities.add(new Creeper(level));
        entities.add(new Minecart(level, -24.5, 64.0, -30.5, 2));
        entities.add(new ItemEntity(level, 0, 0, 0, new ItemInstance(Item.yellowDust)));
        entities.add(new ItemEntity(level, 0, 0, 0, new ItemInstance(Item.bucket_lava)));
        // Seventy torches lying round the camera, in pairs as far from it as each other, for more lights than the
        // volume takes.
        for (int i = 0; i < 70; i++) {
            int k = i / 2;
            double dx = (k % 7) * 3 + 4 + (i % 2 == 0 ? 0 : 0);
            double dz = (k / 7) * 3 - 14;
            double sign = i % 2 == 0 ? 1.0 : -1.0;
            ItemEntity torch = new ItemEntity(level, 0.5 + sign * dx, 64.125, 0.5 + dz, new ItemInstance(Tile.torch));
            torches.add(torch);
        }

        entities.addAll(torches);
        for (int i = 0; i < 6; i++) {
            FallingTile t = new FallingTile(level, 0, 0, 0, i % 2 == 0 ? Tile.sand.id : Tile.gravel.id);
            falling.add(t);
        }

        entities.addAll(falling);
    }

    static void placeScene(RefLevel level, int frame, boolean nether) {
        double t = frame;
        Entity player = entities.get(0);
        pos(player, 2.5 + t * 0.21, 64.0, 3.5 - t * 0.13, 2.5 + (t - 1) * 0.21, 64.0, 3.5 - (t - 1) * 0.13);
        Entity item = entities.get(1);
        pos(item, -3.2, 64.125 + 0.01 * frame, 2.4, -3.2, 64.125, 2.4);
        Entity zombie = entities.get(2);
        pos(zombie, -8.5 + t * 0.07, 64.0, -3.5, -8.5 + (t - 1) * 0.07, 64.0, -3.5);
        Entity fireball = entities.get(3);
        pos(fireball, 12.5 - t * 0.9, 70.2, -6.5, 12.5 - (t - 1) * 0.9, 70.2, -6.5);
        PrimedTnt tnt = (PrimedTnt)entities.get(4);
        pos(tnt, 20.5, 64.0, 0.5, 20.5, 64.0, 0.5);
        tnt.life = 37 - frame * 3;
        Creeper creeper = (Creeper)entities.get(5);
        pos(creeper, -24.5, 64.0, 10.5, -24.5, 64.0, 10.5);
        try {
            set(creeper, Creeper.class, "oldSwell", Math.max(frame * 3 - 3, 0));
            set(creeper, Creeper.class, "swell", frame * 3);
        } catch (Exception e) {
            throw new RuntimeException(e);
        }

        Minecart cart = (Minecart)entities.get(6);
        pos(cart, -24.5, 64.0, -30.5, -24.5, 64.0, -30.5);
        cart.fuel = frame < 6 ? 300 : 0;
        pos(entities.get(7), 8.5, 64.125, -20.5, 8.5, 64.125, -20.5);
        for (Entity torch : torches) {
            pos(torch, torch.x, torch.y, torch.z, torch.x, torch.y, torch.z);
        }

        pos(entities.get(8), -30.5, 64.125, 20.5, -30.5, 64.125, 20.5);
        // The falling blocks: three near each other over the open ground and by the lava, one in the room by its
        // torch, one far off, one in the Nether's dark; each falls a little each frame.
        double[][] at = {
            {-1.5, 72.3, -4.5, 0.7}, {-0.5, 68.75, -4.5, 0.55}, {6.5, 67.2, -10.5, 0.9},
            {-14.5, 68.4, -14.5, 0.35}, {40.5, 80.25, 40.5, 1.3}, {1.5, 70.05, -3.5, 0.25}
        };
        for (int i = 0; i < falling.size(); i++) {
            double[] p = at[i];
            double y = Math.max(p[1] - p[3] * frame, 64.5);
            double oy = Math.max(p[1] - p[3] * (frame - 1), 64.5);
            pos(falling.get(i), p[0], y, p[2], p[0], oy, p[2]);
        }
    }

    static int frameEntities(RefLevel level, int frame) {
        List<Entity> all = level.getAllEntities();
        all.clear();
        for (Entity e : entities) {
            if (e.removed) {
                continue;
            }

            all.add(e);
        }

        return all.size();
    }

    static Lightning lightning;

    /** The volume's textures read back, a hash for each brick that is not all zero. */
    static void textures(LightVolume volume) throws Exception {
        for (String name : new String[]{"worldTexture", "dynamicTexture", "fallingTexture"}) {
            int texture = (Integer)get(volume, LightVolume.class, name);
            int bpp = name.equals("dynamicTexture") ? 1 : 4;
            int size = 256 * 128 * 256 * bpp;
            ByteBuffer buffer = MemoryUtil.memAlloc(size);
            GL46C.glGetTextureImage(texture, 0, bpp == 1 ? GL46C.GL_RED : GL46C.GL_RGBA, GL46C.GL_UNSIGNED_BYTE, buffer);
            byte[] all = new byte[size];
            buffer.get(all);
            MemoryUtil.memFree(buffer);
            byte[] brick = new byte[16 * 16 * 16 * bpp];
            StringBuilder s = new StringBuilder("texture ").append(name);
            int count = 0;
            for (int b = 0; b < 2048; b++) {
                int bx = (b & 15) << 4;
                int by = (b >> 4 & 7) << 4;
                int bz = (b >> 7) << 4;
                int at = 0;
                boolean any = false;
                for (int lz = 0; lz < 16; lz++) {
                    for (int ly = 0; ly < 16; ly++) {
                        int from = (((bz + lz) * 128 + by + ly) * 256 + bx) * bpp;
                        System.arraycopy(all, from, brick, at, 16 * bpp);
                        at += 16 * bpp;
                    }
                }

                for (byte v : brick) {
                    if (v != 0) {
                        any = true;
                        break;
                    }
                }

                if (any) {
                    s.append(' ').append(b).append(':').append(hex(fnv(brick, 0, brick.length)));
                    count++;
                }
            }

            out.append(s).append('\n');
        }
    }

    static void volumeState(RefLevel level, LightVolume volume) throws Exception {
        int count = (Integer)get(volume, LightVolume.class, "lastLightCount");
        float[] lights = (float[])get(volume, LightVolume.class, "lights");
        line("lights", count);
        for (int i = 0; i < count; i++) {
            line("l", lights[i * 4], lights[i * 4 + 1], lights[i * 4 + 2], lights[i * 4 + 3]);
        }

        float[] data = frameData();
        line("volume", Arrays.copyOfRange(data, FrameUniforms.VOLUME, FrameUniforms.VOLUME + 4));
        byte[] costs = (byte[])get(volume, LightVolume.class, "costs");
        byte[] dynamic = (byte[])get(volume, LightVolume.class, "dynamic");
        line("arrays", hex(fnv(costs, 0, costs.length)), hex(fnv(dynamic, 0, dynamic.length)));
        Object fallingLight = get(volume, LightVolume.class, "fallingLight");
        Class<?> fl = fallingLight.getClass();
        int results = (Integer)call(fallingLight, fl, "resultCount", new Class<?>[0]);
        StringBuilder s = new StringBuilder("falling ").append(results);
        for (int i = 0; i < results; i++) {
            int cell = (Integer)call(fallingLight, fl, "resultCell", new Class<?>[]{int.class}, i);
            int texel = (Integer)call(fallingLight, fl, "resultTexel", new Class<?>[]{int.class}, i);
            s.append(' ').append(cell).append(':').append(texel);
        }

        out.append(s).append('\n');
        // The light a falling block is drawn in, round each of them.
        StringBuilder at = new StringBuilder("fallingAt");
        for (Entity e : falling) {
            if (e.removed) {
                continue;
            }

            int x0 = (int)Math.floor(e.x) - 1;
            int y0 = (int)Math.floor(e.y - 0.5) - 1;
            int z0 = (int)Math.floor(e.z) - 1;
            for (int x = x0; x <= x0 + 2; x++) {
                for (int y = y0; y <= y0 + 3; y++) {
                    for (int z = z0; z <= z0 + 2; z++) {
                        int light = level.getLightColor(x, y, z, 0);
                        at.append(' ').append(volume.fallingLightAt(x, y, z, light));
                    }
                }
            }
        }

        out.append(at).append('\n');
        textures(volume);
    }

    static void scene(boolean nether) throws Exception {
        RefLevel level = newLevel(0);
        build(level);
        RefLevel scene = level;
        if (nether) {
            // The same chunks under the Nether's ceiling: the volume reads no sky light, and the falling blocks keep
            // none from anything.
            scene = newLevel(-1);
            scene.source.chunks.putAll(level.source.chunks);
        }

        line("scene", nether ? "nether" : "overworld");
        chunks(level, null);
        spawnScene(scene);
        LightVolume volume = new LightVolume();
        volume.setLevel(scene);
        // Every box the level renderer would be told of, handed on to the volume as LevelRenderer did.
        final LightVolume v = volume;
        final StringBuilder told = new StringBuilder();
        LevelListener listener = (LevelListener)Proxy.newProxyInstance(LevelListener.class.getClassLoader(), new Class<?>[]{LevelListener.class}, (proxy, method, a) -> {
            switch (method.getName()) {
                case "tileChanged" -> {
                    int x = (Integer)a[0], y = (Integer)a[1], z = (Integer)a[2];
                    v.blocksChanged(x, y, z, x, y, z);
                    told.append(' ').append(x).append(',').append(y).append(',').append(z).append(',').append(x).append(',').append(y).append(',').append(z);
                }
                case "setTilesDirty" -> {
                    v.blocksChanged((Integer)a[0], (Integer)a[1], (Integer)a[2], (Integer)a[3], (Integer)a[4], (Integer)a[5]);
                    told.append(' ').append(a[0]).append(',').append(a[1]).append(',').append(a[2]).append(',').append(a[3]).append(',').append(a[4]).append(',').append(a[5]);
                }
                case "hashCode" -> {
                    return System.identityHashCode(proxy);
                }
                case "equals" -> {
                    return proxy == a[0];
                }
                default -> {
                }
            }
            return null;
        });
        scene.addListener(listener);
        // Made on an easy level, so that it sets no fire where it strikes.
        int difficulty = scene.difficulty;
        scene.difficulty = 0;
        lightning = new Lightning(scene, 25.5, 64.0, 25.5);
        scene.difficulty = difficulty;
        pos(lightning, 25.5, 64.0, 25.5, 25.5, 64.0, 25.5);
        int frames = nether ? 5 : 13;
        for (int frame = 0; frame < frames; frame++) {
            long time = 5000L + frame;
            set(get(scene, Level.class, "levelData"), LevelData.class, "time", time);
            float a = new float[]{0.0F, 0.25F, 0.5F, 0.75F, 0.1F}[frame % 5];
            double cx = frame >= 8 && frame < 11 ? 36.5 : 0.5;
            double cy = 66.62;
            double cz = 0.5;
            placeScene(scene, frame, nether);
            if (frame == 4) {
                entities.get(1).removed = true;
            }

            if (frame == 7) {
                for (Entity t : torches) {
                    t.removed = true;
                }
            }

            if (frame == 10) {
                falling.get(0).removed = true;
            }

            frameEntities(scene, frame);
            scene.levelEntities.clear();
            if (frame >= 1 && frame <= 3) {
                set(lightning, Lightning.class, "life", frame == 2 ? -1 : 1);
                scene.levelEntities.add(lightning);
            }

            line("frame", frame, time, a, cx, cy, cz);
            for (Entity e : scene.getAllEntities()) {
                entityLine(e, false);
            }

            for (Entity e : scene.levelEntities) {
                entityLine(e, true);
            }

            if (frame == 5 && !nether) {
                // A torch put down and a wall opened: the light settles, and the renderer hears of every block whose
                // light changed, as the game's light engine told it.
                byte[][] before = snapshot(level);
                told.setLength(0);
                scene.setTile(2, 64, -2, Tile.torch.id);
                scene.setTile(-10, 66, -15, 0);
                drain(scene);
                chunks(level, before);
                line("told" + told);
            }

            // Every section that is due read, as many updates as the volume's 1.5 ms a frame takes: the Rust test reads
            // them all at once. Updating again in the same frame changes nothing else (the time stands still).
            int read;
            do {
                volume.update(scene, cx, cy, cz, a);
                read = (Integer)get(volume, LightVolume.class, "sectionsRead");
            } while (read > 0);

            volumeState(scene, volume);
        }
    }

    // ------------------------------------------------------------------------------------------------ the shadow

    static class FakeRenderer extends LevelRenderer {
        FakeRenderer() {
            super(null, (net.minecraft.client.renderer.Textures)null);
        }

        static float reach;

        @Override
        public float getTerrainReach() {
            return reach;
        }

        @Override
        public int renderShadowCasters(Culler culler, double x, double y, double z, float reach, float a) {
            return 0;
        }
    }

    static void shadow() throws Exception {
        SunShadow shadow = new SunShadow();
        FakeRenderer renderer = (FakeRenderer)unsafe.allocateInstance(FakeRenderer.class);
        Atmosphere sun = (Atmosphere)unsafe.allocateInstance(Atmosphere.class);
        double x = 100.25;
        double y = 70.5;
        double z = -40.75;
        float[] reaches = {204.0F, 100.0F, 30.0F, 300.0F, 52.0F};
        for (int frame = 0; frame < 64; frame++) {
            // The sun through a day and a night; the camera walking, climbing, and now and then jumping far off.
            double turn = frame / 64.0 * 2.0 * Math.PI + 0.05;
            float sunY = (float)Math.cos(turn);
            float sunZ = (float)Math.sin(turn);
            if (frame == 30) {
                // Low over the horizon: held at the lowest the light is taken to stand.
                sunY = 0.01F;
                sunZ = -0.99995F;
            }

            sun.sunHeight = sunY;
            sun.sunY = sunY;
            sun.sunZ = sunZ;
            x += frame % 9 == 8 ? 61.3 : 0.37;
            y += frame % 5 == 0 ? 0.2 : -0.07;
            z += frame % 13 == 12 ? -48.9 : 0.29;
            FakeRenderer.reach = reaches[frame / 13];
            boolean sky = frame != 20 && frame != 21;
            shadow.render(renderer, sun, sky, x, y, z, 0.5F);
            line("shadow", frame, sky, sunY, sunZ, x, y, z, FakeRenderer.reach);
            float[] data = frameData();
            line("info", Arrays.copyOfRange(data, FrameUniforms.SHADOW_INFO, FrameUniforms.SHADOW_INFO + 4));
            if (!sky) {
                continue;
            }

            line("matrix", Arrays.copyOfRange(data, FrameUniforms.SHADOW, FrameUniforms.SHADOW + 16));
            StringBuilder s = new StringBuilder("box");
            for (String name : new String[]{"u0", "u1", "v0", "v1", "z0", "z1", "ly", "lz"}) {
                s.append(' ').append(f((Float)get(shadow, SunShadow.class, name)));
            }

            for (String name : new String[]{"anchorX", "anchorY", "anchorZ"}) {
                s.append(' ').append(d((Double)get(shadow, SunShadow.class, name)));
            }

            out.append(s).append('\n');
            StringBuilder seen = new StringBuilder("visible ");
            for (int bx = -12; bx <= 12; bx += 3) {
                for (int by = 0; by < 8; by += 2) {
                    for (int bz = -12; bz <= 12; bz += 4) {
                        double x0 = Math.floor(x / 16.0) * 16 + bx * 16;
                        double z0 = Math.floor(z / 16.0) * 16 + bz * 16;
                        AABB bb = AABB.newPermanent(x0, by * 16, z0, x0 + 16, by * 16 + 16, z0 + 16);
                        seen.append(shadow.isVisible(bb) ? '1' : '0');
                    }
                }
            }

            out.append(seen).append('\n');
        }
    }

    // ------------------------------------------------------------------------------------------------ fakes

    static class FakeMc extends Minecraft {
        FakeMc() {
            super(0, 0, false);
        }

        @Override
        public void onCrash(CrashReport crashReport) {
        }
    }

    /** Never constructed: a level whose light is what the script says. */
    static class FakeLevel extends Level {
        static int light;

        FakeLevel() {
            super(null, null, 0L);
        }

        @Override
        public int getLightColor(int x, int y, int z, int minBlock) {
            return light;
        }

        @Override
        public void playSound(double x, double y, double z, String name, float volume, float pitch) {
        }
    }

    /** Never constructed: the camera entity, under water or in lava as the script says. */
    static class FakeCamera extends Pig {
        boolean underWater;
        boolean underLava;

        FakeCamera() {
            super(null);
        }

        @Override
        public boolean isUnderLiquid(Material material) {
            return material == Material.water ? this.underWater : material == Material.lava && this.underLava;
        }
    }

    /**
     * Gives every block its icons, as the client's texture atlas does at start (LightRef.registerIcons): the lit
     * furnace and the jack-o'-lantern find their glowing face by comparing icons.
     */
    static void registerIcons() {
        Map<String, Icon> icons = new HashMap<>();
        IconRegister register = new IconRegister() {
            public Icon registerIcon(String name) {
                return icons.computeIfAbsent(name, n -> newIcon());
            }

            public Icon getMissingIcon() {
                return this.registerIcon("missing");
            }
        };
        for (Tile tile : Tile.tiles) {
            if (tile != null) {
                tile.registerIcons(register);
            }
        }
    }

    static Icon newIcon() {
        return (Icon)Proxy.newProxyInstance(Icon.class.getClassLoader(), new Class<?>[]{Icon.class}, (proxy, method, args) -> {
            switch (method.getName()) {
                case "hashCode":
                    return System.identityHashCode(proxy);
                case "equals":
                    return proxy == args[0];
                case "toString":
                    return "icon";
                default:
                    break;
            }

            Class<?> r = method.getReturnType();
            if (r == int.class) {
                return 0;
            } else if (r == float.class) {
                return 0.0F;
            } else if (r == double.class) {
                return 0.0;
            } else if (r == boolean.class) {
                return false;
            }

            return null;
        });
    }
}
