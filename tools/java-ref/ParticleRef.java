import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.nio.ByteBuffer;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.awt.image.BufferedImage;
import javax.imageio.ImageIO;
import net.minecraft.client.Minecraft;
import net.minecraft.client.Options;
import net.minecraft.client.particle.FallingLeafParticle;
import net.minecraft.client.particle.LocalWind;
import net.minecraft.client.particle.Particle;
import net.minecraft.client.particle.ParticleEngine;
import net.minecraft.client.particle.TakeAnimationParticle;
import net.minecraft.client.particle.TerrainParticle;
import net.minecraft.client.renderer.Atmosphere;
import net.minecraft.client.renderer.GameRenderer;
import net.minecraft.client.renderer.LevelRenderer;
import net.minecraft.client.renderer.Textures;
import net.minecraft.client.renderer.TileRenderer;
import net.minecraft.client.renderer.Wind;
import net.minecraft.client.renderer.WorldLight;
import net.minecraft.client.renderer.texture.AtlasSprite;
import net.minecraft.client.renderer.texture.TextureAtlas;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.animal.Pig;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.FoliageColor;
import net.minecraft.world.level.GrassColor;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelListener;
import net.minecraft.world.level.biome.Biome;
import net.minecraft.world.level.chunk.ChunkSource;
import net.minecraft.world.level.chunk.EmptyLevelChunk;
import net.minecraft.world.level.chunk.LevelChunk;
import net.minecraft.world.level.dimension.Dimension;
import net.minecraft.world.level.storage.MemoryLevelStorage;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.level.tile.entity.TileEntity;
import net.minecraft.world.phys.Vec3;

/**
 * Prints reference data from the Java PrimeCraft's particles and weather for pc-client's parity tests
 * (crates/client/tests/particle_parity.rs), from the game's compiled classes, drawing randoms as an exact run does.
 * minecraft/bin predates util.Randoms, so WP07's agent (agent/EntityRefAgent.java, which also rewrites the particle
 * classes and lets GameRenderer.renderWeather run without GL) seeds the entity randoms and Math.random as an exact run
 * would. Build the agent as its header says, then:
 *
 *   JAVA="C:/Program Files/Java/jdk-25/bin/java.exe"
 *   L=D:/Downoloads/MinecraftMod/libraries/org/lwjgl/lwjgl/3.4.3
 *   CP="D:/Downoloads/MinecraftMod/minecraft/bin;$L/lwjgl-3.4.3.jar;$L/lwjgl-3.4.3-natives-windows.jar;target/entityref/agent.jar"
 *   RUN=("$JAVA" -javaagent:target/entityref/agent.jar -cp "$CP" tools/java-ref/ParticleRef.java)
 *   "${RUN[@]}" particles | gzip -9n > crates/client/tests/data/particles.txt.gz
 *   "${RUN[@]}" weather | gzip -9n > crates/client/tests/data/weather.txt.gz
 *   "${RUN[@]}" bench [particles] [ticks]
 *
 * Keep this file ASCII. Floats and doubles are their raw bits in hex. The test world, the made-up block textures and
 * the made-up colour maps are repeated in the Rust test: change both together.
 *
 * particles: a test world of 5 x 5 chunks (a grass floor with a pond, a lava pool, a tree, a wall, a fence, a house
 * and a row of blocks to break), the wind gusting and turning, and every kind of particle made in it by name, as
 * LevelRenderer.addParticle makes them, beside the camera; blocks broken into chips and knocked by blows. The script
 * is printed as it runs, for the Rust test to replay: each tick a hash of every particle's state, and every
 * particle's place, motion, age and size on some ticks. Then a layer filled to its cap, a cobweb's chips held in it,
 * and falling leaves carried off by a stream.
 *
 * weather: the wind in the open at sampled points and times; LocalWind round the test world's buildings for eight
 * ways of the wind; GameRenderer.tickRain's splashes and sounds round four places; renderWeather's rain streaks, read
 * back from its tesselator; and SnowFall's map of columns and its flakes' motion, where snowy and other biomes meet.
 *
 * bench: so many particles of every kind ticking in the wind, timed after a warm-up.
 */
public class ParticleRef {
    static final StringBuilder out = new StringBuilder();
    static sun.misc.Unsafe unsafe;
    static Options options;
    static NoGame mc;
    static TextureAtlas blockAtlas;
    static FakeTextures textures;

    // ------------------------------------------------------------------------------------------------ printing

    static String f(float v) {
        return Integer.toHexString(Float.floatToRawIntBits(v));
    }

    static String d(double v) {
        return Long.toHexString(Double.doubleToRawLongBits(v));
    }

    static String b(boolean v) {
        return v ? "1" : "0";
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
            } else if (p instanceof Boolean) {
                out.append(b((Boolean)p));
            } else {
                out.append(p);
            }
        }

        out.append('\n');
    }

    /** FNV-1a over little-endian values, as the Rust test hashes them. */
    static final class Hash {
        long h = 0xcbf29ce484222325L;

        void b(int v) {
            this.h ^= v & 0xFF;
            this.h *= 0x100000001b3L;
        }

        void i(int v) {
            for (int k = 0; k < 4; k++) {
                this.b(v >> 8 * k);
            }
        }

        void l(long v) {
            for (int k = 0; k < 8; k++) {
                this.b((int)(v >> 8 * k));
            }
        }

        void d(double v) {
            this.l(Double.doubleToRawLongBits(v));
        }

        void f(float v) {
            this.i(Float.floatToRawIntBits(v));
        }

        void bytes(byte[] bytes) {
            for (byte x : bytes) {
                this.b(x);
            }
        }

        String hex() {
            return Long.toHexString(this.h);
        }
    }

    // ------------------------------------------------------------------------------------------------ reflection

    static Field field(Class<?> owner, String name) throws Exception {
        Field f = owner.getDeclaredField(name);
        f.setAccessible(true);
        return f;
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

    // ------------------------------------------------------------------------------------------------ the game

    /** A game never started, made without its constructor: it holds the options, the level, the camera and the engine. */
    static final class NoGame extends Minecraft {
        NoGame() {
            super(0, 0, false);
        }

        public void onCrash(net.minecraft.client.CrashReport crashReport) {
        }
    }

    /** Never constructed: textures that are only the made-up block atlas. */
    static final class FakeTextures extends Textures {
        FakeTextures() {
            super(null, null);
        }

        @Override
        public TextureAtlas getBlockAtlas() {
            return blockAtlas;
        }
    }

    static long mix(long z) {
        z = (z ^ z >>> 30) * 0xBF58476D1CE4E5B9L;
        z = (z ^ z >>> 27) * 0x94D049BB133111EBL;
        return z ^ z >>> 31;
    }

    /** The first particle id: pc_client::particle::particle_engine::FIRST_ID. */
    static final int FIRST_ID = 1 << 30;
    /** The salt of the engine's random in exact runs: ParticleEngine's RANDOM_SALT in Rust. */
    static final long ENGINE_SALT = 0x5041525449434C45L;

    static void resetRandoms() throws Exception {
        Field counter = field(Entity.class, "entityCounter");
        counter.setInt(null, FIRST_ID);
        EntityRefAgent.reset();
    }

    static int colormapPixel(int i, int salt) {
        int h = (i + salt) * -1640531535;
        h ^= h >>> 15;
        h *= 0x2C1B3C6D;
        h ^= h >>> 12;
        return h & 0xFFFFFF;
    }

    static void setUp() throws Exception {
        Field theUnsafe = sun.misc.Unsafe.class.getDeclaredField("theUnsafe");
        theUnsafe.setAccessible(true);
        unsafe = (sun.misc.Unsafe)theUnsafe.get(null);
        mc = (NoGame)unsafe.allocateInstance(NoGame.class);
        options = (Options)unsafe.allocateInstance(Options.class);
        options.fancyGraphics = true;
        options.ambientOcclusion = true;
        mc.options = options;
        field(Minecraft.class, "instance").set(null, mc);
        TileRenderer.fancyGraphics = true;
        Tile.leaves.setFancy(true);
        GameRenderer.anaglyph3d = false;
        int[] grass = new int[65536];
        int[] foliage = new int[65536];
        for (int i = 0; i < 65536; i++) {
            grass[i] = colormapPixel(i, 0);
            foliage[i] = colormapPixel(i, 77777);
        }

        GrassColor.init(grass);
        FoliageColor.init(foliage);
        blockAtlas = makeAtlas();
        textures = (FakeTextures)unsafe.allocateInstance(FakeTextures.class);
        mc.textures = textures;
        particleFields();
    }

    // ------------------------------------------------------------------------------------------------ made-up textures

    /** Textures with holes, see crates/client/tests/particle_parity.rs: `texture`. */
    static final String[] CUTOUT = {"sapling", "flower", "rose", "mushroom", "reeds", "tallgrass", "deadbush", "fern",
        "torch", "fire", "web", "rail", "ladder", "lever", "crops", "redstone_dust", "door", "trapdoor", "repeater",
        "cake", "bed", "mob_spawner", "stem", "netting", "scaffold"};

    static int[] texture(String name) {
        Random r = new Random(name.hashCode());
        boolean cutout = false;
        for (String c : CUTOUT) {
            cutout |= name.contains(c);
        }

        int[] argb = new int[256];
        for (int y = 0; y < 16; y++) {
            for (int x = 0; x < 16; x++) {
                int rgb = r.nextInt(0x1000000);
                int alpha;
                if (name.contains("leaves")) {
                    alpha = r.nextInt(4) == 0 ? 0 : 255;
                } else if (name.contains("glass")) {
                    alpha = x == 0 || y == 0 || x == 15 || y == 15 ? 255 : 0;
                } else if (cutout) {
                    alpha = Math.abs(x - 7.5) + Math.abs(y - 7.5) <= 6.0 ? 255 : 0;
                } else {
                    alpha = 255;
                }

                argb[y * 16 + x] = alpha << 24 | rgb;
            }
        }

        return argb;
    }

    static byte[] png(int[] argb) throws Exception {
        BufferedImage image = new BufferedImage(16, 16, BufferedImage.TYPE_INT_ARGB);
        image.setRGB(0, 0, 16, 16, argb, 0, 16);
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        ImageIO.write(image, "png", bytes);
        return bytes.toByteArray();
    }

    static TextureAtlas makeAtlas() throws Exception {
        TextureAtlas atlas = new TextureAtlas(TextureAtlas.BLOCKS);
        atlas.addRegistrar(Tile::registerAllIcons);
        Map<String, byte[]> made = new HashMap<>();
        TextureAtlas.ResourceSource source = path -> {
            if (path.endsWith("_e.png")) {
                return null;
            }

            String name = path.substring(path.lastIndexOf('/') + 1, path.length() - 4);
            try {
                byte[] bytes = made.get(name);
                if (bytes == null) {
                    bytes = png(texture(name));
                    made.put(name, bytes);
                }

                return new ByteArrayInputStream(bytes);
            } catch (Exception e) {
                throw new RuntimeException(e);
            }
        };
        atlas.stitch(source, 8192, 0, 0);
        return atlas;
    }

    // ------------------------------------------------------------------------------------------------ the level

    static class MapSource implements ChunkSource {
        Level level;
        final Map<Long, LevelChunk> chunks = new HashMap<>();

        static long key(int x, int z) {
            return ((long)x << 32) ^ (z & 0xFFFFFFFFL);
        }

        public boolean hasChunk(int x, int z) {
            return this.chunks.containsKey(key(x, z));
        }

        /** One empty chunk for every place it holds none, as the game's chunk caches keep one. */
        LevelChunk empty;

        public LevelChunk getChunk(int x, int z) {
            LevelChunk c = this.chunks.get(key(x, z));
            if (c != null) {
                return c;
            }

            if (this.empty == null) {
                this.empty = new EmptyLevelChunk(this.level, new byte[32768], 0, 0);
            }

            return this.empty;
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
            return "ParticleRef";
        }
    }

    static MapSource nextSource;

    /** A level of made chunks, which prints the sounds played in it. */
    static class RefLevel extends Level {
        MapSource source;

        RefLevel(long seed) {
            super(new MemoryLevelStorage(), "ref", Dimension.getNew(0), seed);
        }

        protected ChunkSource createChunkSource() {
            this.source = nextSource;
            this.source.level = this;
            return this.source;
        }

        void put(LevelChunk chunk) {
            this.source.chunks.put(MapSource.key(chunk.x, chunk.z), chunk);
        }

        @Override
        public void playSound(double x, double y, double z, String name, float volume, float pitch) {
            line("sound", name, x, y, z, volume, pitch);
        }
    }

    /** The row of blocks to break, at z 14, y 64, x -16 to 30 step 2. */
    static final int[] ROW = {1, 2, 3, 4, 5, 12, 13, 17, 18, 20, 44, 50, 38, 31, 55, 47, 79, 78, 81, 35, 46, 86, 66, 89};

    /** The test world's block at x, y, z (from the world's own origin); particle_parity.rs's `block` is the same. */
    static int block(int x, int y, int z) {
        if (x >= 4 && x <= 12 && z >= -12 && z <= -4 && y >= 60 && y <= 63) {
            return 9;
        }

        if (x >= -12 && x <= -8 && z >= 4 && z <= 8 && y >= 62 && y <= 63) {
            return 11;
        }

        if (y < 60) {
            return 1;
        }

        if (y < 63) {
            return 3;
        }

        if (y == 63) {
            return 2;
        }

        if (x == -6 && z == -6 && y <= 69) {
            return 17;
        }

        if (x >= -9 && x <= -3 && z >= -9 && z <= -3 && y >= 67 && y <= 70) {
            return 18;
        }

        if (x == 16 && z >= -8 && z <= 8 && y <= 67) {
            return 1;
        }

        if (x == 20 && z >= -4 && z <= 4 && y == 64) {
            return 85;
        }

        if (x >= 24 && x <= 30 && z >= -6 && z <= 0 && y <= 68) {
            if (y == 68) {
                return 1;
            }

            boolean wall = x == 24 || x == 30 || z == -6 || z == 0;
            boolean door = x == 27 && z == 0 && y <= 65;
            return wall && !door ? 5 : 0;
        }

        if (z == 14 && y == 64 && x >= -16 && x <= 30 && (x & 1) == 0) {
            return ROW[(x + 16) / 2];
        }

        return 0;
    }

    /** The data of the test world's block at x, y, z. */
    static int data(int x, int y, int z) {
        int id = block(x, y, z);
        if (id == 18) {
            return Math.floorMod(x + y + z, 3);
        } else if (id == 50) {
            return 5;
        } else if (id == 31) {
            return 1;
        } else if (id == 35) {
            return 14;
        }

        return 0;
    }

    static byte[] terrain(int cx, int cz, int ox, int oz) {
        byte[] blocks = new byte[32768];
        for (int x = 0; x < 16; x++) {
            for (int z = 0; z < 16; z++) {
                for (int y = 0; y < 128; y++) {
                    blocks[x << 11 | z << 7 | y] = (byte)block(cx * 16 + x - ox, y, cz * 16 + z - oz);
                }
            }
        }

        return blocks;
    }

    /** The test world of 5 x 5 chunks round its origin, which lies at ox, oz (whole chunks). */
    static RefLevel buildLevel(int ox, int oz) {
        nextSource = new MapSource();
        RefLevel level = new RefLevel(42L);
        int cx0 = ox >> 4;
        int cz0 = oz >> 4;
        for (int cx = cx0 - 2; cx <= cx0 + 2; cx++) {
            for (int cz = cz0 - 2; cz <= cz0 + 2; cz++) {
                LevelChunk c = new LevelChunk(level, terrain(cx, cz, ox, oz), cx, cz);
                level.put(c);
                c.recalcHeightmap();
            }
        }

        for (int x = -32; x < 48; x++) {
            for (int z = -32; z < 48; z++) {
                for (int y = 60; y < 72; y++) {
                    int data = data(x, y, z);
                    if (data != 0) {
                        level.setTileAndDataRaw(x + ox, y, z + oz, block(x, y, z), data);
                    }
                }
            }
        }

        level.random.setSeed(4242L);
        return level;
    }

    /** What the level tells its listeners: particles by name go to the real LevelRenderer.addParticle. */
    static final class Listener implements LevelListener {
        final LevelRenderer renderer;

        Listener(LevelRenderer renderer) {
            this.renderer = renderer;
        }

        public void tileChanged(int x, int y, int z) {
        }

        public void setTilesDirty(int x0, int y0, int z0, int x1, int y1, int z1) {
        }

        public void playSound(String name, double x, double y, double z, float volume, float pitch) {
        }

        public void addParticle(String name, double x, double y, double z, double xa, double ya, double za) {
            this.renderer.addParticle(name, x, y, z, xa, ya, za);
        }

        public void entityAdded(Entity entity) {
        }

        public void entityRemoved(Entity entity) {
        }

        public void skyColorChanged() {
        }

        public void playStreamingMusic(String name, int x, int y, int z) {
        }

        public void tileEntityChanged(int x, int y, int z, TileEntity te) {
        }

        public void levelEvent(Player source, int type, int x, int y, int z, int data) {
        }
    }

    static Pig camera(double x, double y, double z) throws Exception {
        Pig pig = (Pig)unsafe.allocateInstance(Pig.class);
        pig.x = pig.xOld = x;
        pig.y = pig.yOld = y;
        pig.z = pig.zOld = z;
        return pig;
    }

    static ParticleEngine engine(Level level, Wind wind) throws Exception {
        ParticleEngine engine = new ParticleEngine(level, textures, wind);
        set(engine, ParticleEngine.class, "random", new Random(mix(ENGINE_SALT)));
        return engine;
    }

    static LevelRenderer levelRenderer(Level level) throws Exception {
        LevelRenderer renderer = (LevelRenderer)unsafe.allocateInstance(LevelRenderer.class);
        set(renderer, LevelRenderer.class, "mc", mc);
        set(renderer, LevelRenderer.class, "level", level);
        return renderer;
    }

    static void tickWind(Wind wind, float strength, float angle) throws Exception {
        call(wind, Wind.class, "tick", new Class<?>[]{float.class, float.class}, strength, angle);
    }

    // ------------------------------------------------------------------------------------------------ particles

    static Field fAge;
    static Field fLifetime;
    static Field fSize;
    static Field fEnding;
    static Field fHeading;
    static Field fTip;
    static Method mState;
    static Field fTumbled;

    static void particleFields() throws Exception {
        fAge = field(Particle.class, "age");
        fLifetime = field(Particle.class, "lifetime");
        fSize = field(Particle.class, "size");
        fEnding = field(Particle.class, "ending");
        fHeading = field(FallingLeafParticle.class, "heading");
        fTip = field(FallingLeafParticle.class, "tip");
        mState = FallingLeafParticle.class.getDeclaredMethod("state");
        mState.setAccessible(true);
        fTumbled = field(TerrainParticle.class, "tumbled");
    }

    @SuppressWarnings("unchecked")
    static List<Particle>[] layers(ParticleEngine engine) throws Exception {
        return (List<Particle>[])get(engine, ParticleEngine.class, "particles");
    }

    /** Adds a particle's state to a hash, as particle_parity.rs's `hash_particle` does. */
    static void hashParticle(Hash h, int layer, int index, Particle p) throws Exception {
        h.i(layer);
        h.i(index);
        h.i(p.entityId);
        h.d(p.x);
        h.d(p.y);
        h.d(p.z);
        h.d(p.xd);
        h.d(p.yd);
        h.d(p.zd);
        h.i(fAge.getInt(p));
        h.i(fLifetime.getInt(p));
        h.f(fSize.getFloat(p));
        h.b(p.onGround ? 1 : 0);
        h.b(p.removed ? 1 : 0);
        h.i(fEnding.getInt(p));
        if (p instanceof FallingLeafParticle) {
            h.f(fHeading.getFloat(p));
            h.f(fTip.getFloat(p));
            h.i((Integer)mState.invoke(p));
        } else if (p instanceof TerrainParticle) {
            h.f(fTumbled.getFloat(p));
        }
    }

    static void printParticle(int layer, int index, Particle p) throws Exception {
        line("p", layer, index, p.getClass().getSimpleName(), p.entityId, p.x, p.y, p.z, p.xd, p.yd, p.zd, fAge.getInt(p),
            fLifetime.getInt(p), fSize.getFloat(p), p.onGround, p.removed, fEnding.getInt(p));
    }

    static void tickLine(int tick, ParticleEngine engine, boolean full) throws Exception {
        List<Particle>[] layers = layers(engine);
        Hash h = new Hash();
        for (int tt = 0; tt < 4; tt++) {
            h.i(layers[tt].size());
            for (int i = 0; i < layers[tt].size(); i++) {
                hashParticle(h, tt, i, layers[tt].get(i));
            }
        }

        line("tick", tick, layers[0].size(), layers[1].size(), layers[2].size(), layers[3].size(), h.hex());
        if (full) {
            for (int tt = 0; tt < 4; tt++) {
                for (int i = 0; i < layers[tt].size(); i++) {
                    printParticle(tt, i, layers[tt].get(i));
                }
            }
        }
    }

    /** The chips a break or a blow just made: what each shows, which the ticks do not. */
    static void printChips(ParticleEngine engine, int from) throws Exception {
        List<Particle> chips = layers(engine)[1];
        for (int i = from; i < chips.size(); i++) {
            TerrainParticle c = (TerrainParticle)chips.get(i);
            byte[] texels = (byte[])get(c, TerrainParticle.class, "texels");
            StringBuilder t = new StringBuilder();
            if (texels == null) {
                t.append('-');
            } else {
                for (byte x : texels) {
                    t.append(String.format("%02x", x & 0xFF));
                }
            }

            Object over = get(c, TerrainParticle.class, "over");
            Object sprite = get(c, Particle.class, "sprite");
            line("chip", i, ((AtlasSprite)sprite).getName(), get(c, TerrainParticle.class, "squareS"),
                get(c, TerrainParticle.class, "squareT"), get(c, TerrainParticle.class, "side"), t,
                get(c, Particle.class, "rCol"), get(c, Particle.class, "gCol"), get(c, Particle.class, "bCol"),
                over == null ? "-" : ((AtlasSprite)over).getName(), get(c, TerrainParticle.class, "overS"),
                get(c, TerrainParticle.class, "overT"), get(c, TerrainParticle.class, "glow"),
                get(c, TerrainParticle.class, "litX"), get(c, TerrainParticle.class, "litY"),
                get(c, TerrainParticle.class, "litZ"), get(c, Particle.class, "bounce"),
                (Float)call(c, Particle.class, "mass", new Class<?>[0]));
        }
    }

    /** The harness's questions about the chips (ParticleEngine's chipsWithHoles and the rest), as the Rust test asks them. */
    static void chipQueries() {
        int[] tumbling = engine.chipTumbling();
        line("chipq", engine.chipsWithHoles(), engine.chipsWhole(true), engine.chipsWhole(false), engine.newChipSpeed(), tumbling[0],
            tumbling[1], tumbling[2], engine.chipFlight(false), engine.chipFlight(true));
        for (int x : new int[]{-16, -14, -4, 0, 2, 4, 6, 8, 10, 12, 30}) {
            line("chipsfor", x, 64, 14, engine.chipsFor(x, 64, 14));
        }
    }

    static Pig cameraEntity;
    static Level level;
    static ParticleEngine engine;
    static LevelRenderer renderer;
    static Random script = new Random(1234L);

    static void moveCamera(double x, double y, double z) throws Exception {
        cameraEntity = camera(x, y, z);
        mc.cameraTargetPlayer = cameraEntity;
        line("camera", x, y, z);
    }

    static double jitter(double spread) {
        return (script.nextDouble() * 2.0 - 1.0) * spread;
    }

    static void spawn(String name, double x, double y, double z, double xa, double ya, double za) {
        line("spawn", name, x, y, z, xa, ya, za);
        renderer.addParticle(name, x, y, z, xa, ya, za);
    }

    static void spawnSome(String name, int n, double x, double y, double z, double spread, double speed) {
        for (int i = 0; i < n; i++) {
            spawn(name, x + jitter(spread), y + jitter(spread * 0.5), z + jitter(spread), jitter(speed), jitter(speed),
                jitter(speed));
        }
    }

    static void destroy(int x, int y, int z) throws Exception {
        int id = level.getTile(x, y, z);
        int data = level.getData(x, y, z);
        int from = layers(engine)[1].size();
        line("destroy", x, y, z, id, data);
        engine.destroy(x, y, z, id, data);
        printChips(engine, from);
    }

    static void crack(int x, int y, int z, int face, Vec3 hit) throws Exception {
        int from = layers(engine)[1].size();
        if (hit == null) {
            line("crack", x, y, z, face);
        } else {
            line("crack", x, y, z, face, hit.x, hit.y, hit.z);
        }

        // In the game a blow always follows the player's pick of the block, which leaves a torch's or a ladder's shape
        // in its Tile (Tile.clip); a blow reads it. Picked here as the game picks it, from the eye above it.
        int id = level.getTile(x, y, z);
        Tile.tiles[id].clip(level, x, y, z, Vec3.newTemp(x + 0.5, y + 2.5, z + 0.5), Vec3.newTemp(x + 0.5, y - 0.5, z + 0.5));
        engine.crack(x, y, z, face, hit);
        printChips(engine, from);
    }

    static void particles() throws Exception {
        Hash atlas = new Hash();
        for (int v : blockAtlas.getLevels()[0]) {
            atlas.i(v);
        }

        line("atlas", blockAtlas.getWidth(), blockAtlas.getHeight(), atlas.hex());
        level = buildLevel(0, 0);
        Wind wind = new Wind();
        engine = engine(level, wind);
        mc.particleEngine = engine;
        renderer = levelRenderer(level);
        level.addListener(new Listener(renderer));
        resetRandoms();
        moveCamera(0.5, 65.62, 0.5);
        // The particles made by name, in the open, over the pond, in the lava pool and under the tree.
        spawnSome("smoke", 3, 0.5, 64.2, 0.5, 1.0, 0.02);
        spawnSome("largesmoke", 2, 2.5, 64.5, 2.5, 1.0, 0.02);
        spawnSome("flame", 2, 1.5, 64.7, -1.5, 0.2, 0.0);
        spawnSome("lava", 3, -10.5, 64.0, 6.5, 1.5, 0.0);
        spawn("note", 0.5, 65.2, 3.5, 0.3, 0.0, 0.0);
        spawn("note", 1.5, 65.2, 3.5, 0.8, 0.0, 0.0);
        spawnSome("heart", 2, -1.5, 65.0, 2.5, 0.5, 0.0);
        spawnSome("portal", 3, 3.5, 64.5, -2.5, 0.5, 1.0);
        spawnSome("explode", 3, -2.5, 64.5, -1.5, 1.0, 0.05);
        spawn("reddust", 0.5, 64.3, -3.5, 0.0, 0.0, 0.0);
        spawn("reddust", 1.5, 64.3, -3.5, 1.0, 0.2, 0.2);
        spawn("reddust", 2.5, 64.3, -3.5, 0.5, 0.0, 1.0);
        spawnSome("snowballpoof", 2, -3.5, 65.0, 3.5, 0.3, 0.0);
        spawnSome("slime", 2, -4.5, 65.0, 3.5, 0.3, 0.0);
        spawnSome("snowshovel", 3, -2.5, 64.2, -4.5, 1.0, 0.05);
        spawn("splash", 8.5, 64.0, -8.5, 0.1, 0.0, -0.05);
        spawnSome("splash", 3, 8.5, 64.0, -8.5, 1.0, 0.0);
        spawnSome("bubble", 4, 8.5, 62.5, -8.5, 1.0, 0.05);
        spawnSome("leaf", 8, -6.0, 66.3, -6.0, 2.5, 0.0);
        spawn("footstep", 0.5, 64.01, 1.5, 0.0, 0.0, 0.0);
        // An item taken by the camera: tick only.
        Pig item = camera(1.5, 64.2, 1.5);
        item.xd = 0.01;
        item.yd = 0.02;
        item.zd = -0.01;
        line("take", item.x, item.y, item.z, item.xd, item.yd, item.zd);
        engine.add(new TakeAnimationParticle(level, item, cameraEntity, -0.5F));
        // Blocks broken into chips, and knocked by blows.
        for (int x : new int[]{-16, -14, 0, 2, 4, 6, 8, 10, 12, 16, 18, 20}) {
            destroy(x, 64, 14);
        }

        for (int face = 0; face < 6; face++) {
            crack(-16, 64, 14, face, null);
        }

        crack(-14, 64, 14, 1, Vec3.newTemp(-13.3, 65.0, 14.6));
        crack(2, 64, 14, 2, Vec3.newTemp(2.5, 64.4, 14.0));
        crack(6, 64, 14, 1, Vec3.newTemp(6.2, 64.5, 14.7));
        crack(4, 64, 14, 3, null);
        chipQueries();
        int[] full = {1, 2, 3, 4, 5, 7, 10, 15, 20, 30, 45, 60, 80, 100, 120, 140, 160};
        int next = 0;
        for (int tick = 1; tick <= 160; tick++) {
            if (tick == 50) {
                moveCamera(24.5, 65.62, -3.5);
                spawnSome("smoke", 4, 27.5, 65.0, -3.5, 1.5, 0.02);
                spawnSome("flame", 2, 26.5, 66.0, -2.5, 0.2, 0.0);
                spawnSome("explode", 3, 21.5, 65.0, 0.5, 1.0, 0.05);
                spawnSome("snowshovel", 4, 18.5, 64.2, 0.5, 1.0, 0.05);
                spawnSome("reddust", 3, 27.5, 64.5, 1.5, 1.0, 0.0);
            } else if (tick == 100) {
                moveCamera(0.5, 65.62, 0.5);
                spawnSome("lava", 3, -10.5, 64.0, 6.5, 1.5, 0.0);
                spawnSome("leaf", 6, -6.0, 66.3, -6.0, 2.5, 0.0);
                spawnSome("smoke", 3, 15.0, 65.0, 0.5, 0.5, 0.02);
            }

            float strength = 0.12F + 0.88F * ((tick * 7) % 80) / 79.0F;
            float angle = 0.3F + tick * 0.031F;
            line("wind", strength, angle);
            tickWind(wind, strength, angle);
            engine.tick();
            boolean show = next < full.length && full[next] == tick;
            if (show) {
                next++;
            }

            tickLine(tick, engine, show);
            if (tick == 20) {
                chipQueries();
            }
        }
    }

    /** The cap of 4000 a layer: a full layer of smoke with lava drops in it that smoke as they fly. */
    static void cap() throws Exception {
        level = buildLevel(0, 0);
        Wind wind = new Wind();
        engine = engine(level, wind);
        mc.particleEngine = engine;
        renderer = levelRenderer(level);
        level.addListener(new Listener(renderer));
        resetRandoms();
        line("cap");
        moveCamera(-6.5, 65.62, 4.5);
        for (int i = 0; i < 3990; i++) {
            spawn("smoke", -6.5 + (i % 20) * 0.25, 64.5 + (i / 400) * 0.3, 4.5 + (i / 20 % 20) * 0.25, 0.0, 0.0, 0.0);
        }

        spawnSome("lava", 20, -10.5, 64.0, 6.5, 1.5, 0.0);
        for (int tick = 1; tick <= 30; tick++) {
            line("wind", 0.5F, 0.7F);
            tickWind(wind, 0.5F, 0.7F);
            engine.tick();
            tickLine(tick, engine, false);
        }
    }

    /** Chips of a cobweb, which stick in it (WebTile.entityInside). */
    static void web() throws Exception {
        level = buildLevel(0, 0);
        Wind wind = new Wind();
        engine = engine(level, wind);
        mc.particleEngine = engine;
        resetRandoms();
        line("web");
        line("set", 14, 64, 14, 30, 0);
        level.setTileAndDataRaw(14, 64, 14, 30, 0);
        moveCamera(14.5, 65.62, 10.5);
        destroy(14, 64, 14);
        for (int tick = 1; tick <= 12; tick++) {
            line("wind", 0.4F, 1.2F);
            tickWind(wind, 0.4F, 1.2F);
            engine.tick();
            tickLine(tick, engine, tick <= 3 || tick == 12);
        }
    }

    /**
     * Falling leaves come down on a stream and float off along it: the water pushes what is in it along its flow
     * (Level.checkAndHandleWater, LiquidTile.handleEntityInside).
     */
    static void stream() throws Exception {
        level = buildLevel(0, 0);
        Wind wind = new Wind();
        engine = engine(level, wind);
        mc.particleEngine = engine;
        renderer = levelRenderer(level);
        level.addListener(new Listener(renderer));
        resetRandoms();
        line("stream");
        // A channel cut into the grass at z 22, from its source at x -24 eastwards, a step shallower each block.
        for (int i = 0; i < 8; i++) {
            line("set", -24 + i, 63, 22, 8, i);
            level.setTileAndDataRaw(-24 + i, 63, 22, 8, i);
        }

        moveCamera(-20.5, 65.62, 18.5);
        for (int i = 0; i < 6; i++) {
            spawn("leaf", -23.3 + i * 0.7, 64.1, 22.5 + jitter(0.2), 0.0, 0.0, 0.0);
        }

        for (int tick = 1; tick <= 80; tick++) {
            line("wind", 0.15F, 2.0F);
            tickWind(wind, 0.15F, 2.0F);
            engine.tick();
            tickLine(tick, engine, tick % 10 == 0);
        }
    }

    // ------------------------------------------------------------------------------------------------ weather

    /** The wind in the open: strength and way through the ticks, its gusts and its velocity at sampled points. */
    static void wind() throws Exception {
        Wind wind = new Wind();
        double[][] points = {{0.5, 64.5, 0.5}, {13.2, 70.1, -40.7}, {-200.5, 90.0, 311.25}, {1000.0, 64.0, -1000.0},
            {-37.75, 65.5, 12.125}, {5.0, 120.0, 5.0}};
        for (int tick = 0; tick < 120; tick++) {
            float strength = 0.12F + 0.88F * ((tick * 13) % 50) / 49.0F;
            float angle = -0.9F + tick * 0.047F;
            tickWind(wind, strength, angle);
            line("w", tick, strength, angle, wind.strength(), wind.dirX(), wind.dirZ());
            for (double[] p : points) {
                float[] v = new float[3];
                wind.velocityAt(p[0], p[1], p[2], v);
                line("g", wind.gustAt(p[0], p[2], 0.0F), wind.gustAt(p[0], p[2], 0.37F), wind.gustAt(p[0], p[2], 1.0F), v[0],
                    v[1], v[2]);
            }
        }
    }

    /** LocalWind round the test world's buildings, for eight ways of the wind and two strengths. */
    static void localWind() throws Exception {
        level = buildLevel(0, 0);
        double[][] points = {{0.5, 64.5, 0.5}, {0.5, 70.5, 0.5}, {0.5, 80.5, 0.5}, {17.5, 64.5, 0.5}, {14.5, 64.5, 0.5},
            {18.5, 65.5, 2.5}, {12.5, 64.2, -1.5}, {16.5, 68.5, 0.5}, {21.5, 64.5, 0.5}, {19.5, 64.5, -0.5},
            {27.5, 65.5, -3.5}, {27.5, 64.5, 0.5}, {27.5, 64.5, 1.5}, {25.5, 67.5, -1.5}, {-6.5, 65.5, -2.5},
            {-5.5, 68.5, -5.5}, {-10.5, 66.5, -6.5}, {8.5, 64.5, -8.5}, {8.5, 63.8, -8.5}, {-10.5, 64.5, 6.5},
            {0.5, 65.0, 14.5}, {3.5, 64.1, 13.5}, {-14.5, 64.5, 13.5}, {30.5, 69.5, -3.5}, {40.5, 64.5, 40.5}};
        for (int s = 0; s < 2; s++) {
            for (int k = 0; k < 8; k++) {
                float strength = s == 0 ? 0.3F : 1.0F;
                float angle = (float)(k * Math.PI / 4.0) + 0.1F;
                Wind wind = new Wind();
                tickWind(wind, strength, angle);
                tickWind(wind, strength, angle);
                LocalWind air = new LocalWind(wind);
                line("lw", strength, angle);
                for (double[] p : points) {
                    float[] v = new float[3];
                    air.velocityAt(level, p[0], p[1], p[2], v);
                    line("v", p[0], p[1], p[2], v[0], v[1], v[2], air.share(level, p[0], p[1], p[2], false),
                        air.share(level, p[0], p[1], p[2], true));
                }
            }
        }
    }

    static GameRenderer gameRenderer(Level level, Atmosphere atm) throws Exception {
        GameRenderer gr = (GameRenderer)unsafe.allocateInstance(GameRenderer.class);
        set(gr, GameRenderer.class, "mc", mc);
        set(gr, GameRenderer.class, "random", new Random());
        set(gr, GameRenderer.class, "atmosphere", atm);
        Class<?> snowClass = Class.forName("net.minecraft.client.renderer.SnowFall");
        Constructor<?> c = snowClass.getDeclaredConstructor();
        c.setAccessible(true);
        set(gr, GameRenderer.class, "snowFall", c.newInstance());
        set(gr, GameRenderer.class, "worldLight", unsafe.allocateInstance(WorldLight.class));
        mc.level = level;
        return gr;
    }

    static Atmosphere atmosphere(float windX, float windZ, float strength, float angle, int windTicks) throws Exception {
        Atmosphere atm = (Atmosphere)unsafe.allocateInstance(Atmosphere.class);
        Wind wind = new Wind();
        for (int i = 0; i < windTicks; i++) {
            tickWind(wind, strength, angle + i * 0.01F);
        }

        set(atm, Atmosphere.class, "air", wind);
        atm.windX = windX;
        atm.windZ = windZ;
        return atm;
    }

    /** GameRenderer.tickRain round four places, and renderWeather's streaks. */
    static void rain() throws Exception {
        level = buildLevel(0, 0);
        level.setRainLevel(1.0F);
        line("rainlevel", 1.0F);
        Wind still = new Wind();
        engine = engine(level, still);
        mc.particleEngine = engine;
        Atmosphere atm = atmosphere(0.31F, 0.12F, 0.7F, 0.4F, 30);
        GameRenderer gr = gameRenderer(level, atm);
        resetRandoms();
        double[][] places = {{0.5, 65.62, 0.5}, {-6.5, 65.62, 6.5}, {27.5, 65.62, -3.5}, {8.5, 64.62, -8.5}};
        int tick = 0;
        for (double[] p : places) {
            for (int fancy = 1; fancy >= 0; fancy--) {
                options.fancyGraphics = fancy == 1;
                moveCamera(p[0], p[1], p[2]);
                for (int n = 0; n < 8; n++) {
                    tick++;
                    set(gr, GameRenderer.class, "tick", tick);
                    line("rain", tick, fancy);
                    call(gr, GameRenderer.class, "tickRain", new Class<?>[0]);
                    for (int tt = 0; tt < 4; tt++) {
                        List<Particle> list = layers(engine)[tt];
                        for (int i = 0; i < list.size(); i++) {
                            printParticle(tt, i, list.get(i));
                        }
                    }

                    engine.setLevel(level);
                }
            }
        }

        level.setRainLevel(0.45F);
        line("rainlevel", 0.45F);
        options.fancyGraphics = true;
        moveCamera(0.5, 65.62, 0.5);
        for (int n = 0; n < 6; n++) {
            tick++;
            set(gr, GameRenderer.class, "tick", tick);
            line("rain", tick, 1);
            call(gr, GameRenderer.class, "tickRain", new Class<?>[0]);
            for (Particle q : layers(engine)[0]) {
                printParticle(0, 0, q);
            }

            engine.setLevel(level);
        }

        // The streaks: frames at places, partial ticks, winds and graphics.
        level.setRainLevel(1.0F);
        line("rainlevel", 1.0F);
        float[][] frames = {{0.5F, 65.62F, 0.5F, 0.0F, 1, 0.31F, 0.12F, 0.7F, 0.4F}, {0.5F, 65.62F, 0.5F, 0.5F, 1, 0.31F, 0.12F, 0.7F, 0.4F},
            {27.5F, 65.62F, -3.5F, 0.25F, 1, -0.6F, 0.4F, 1.0F, 2.5F}, {-6.5F, 70.62F, -6.5F, 0.9F, 0, 0.05F, -0.02F, 0.15F, -0.6F},
            {8.5F, 64.62F, -8.5F, 0.33F, 1, 0.0F, 0.0F, 0.12F, 0.0F}};
        for (float[] fr : frames) {
            Atmosphere a = atmosphere(fr[5], fr[6], fr[7], fr[8], 30);
            set(gr, GameRenderer.class, "atmosphere", a);
            options.fancyGraphics = fr[4] == 1.0F;
            Pig cam = camera(fr[0], fr[1], fr[2]);
            cam.xOld = fr[0] - 0.3;
            cam.yOld = fr[1] + 0.1;
            cam.zOld = fr[2] - 0.2;
            mc.cameraTargetPlayer = cam;
            tick += 7;
            set(gr, GameRenderer.class, "tick", tick);
            EntityRefAgent.captured = new byte[0];
            call(gr, GameRenderer.class, "renderWeather", new Class<?>[]{float.class}, fr[3]);
            byte[] v = EntityRefAgent.captured;
            Hash h = new Hash();
            h.bytes(v);
            line("streaks", cam.x, cam.y, cam.z, cam.xOld, cam.yOld, cam.zOld, fr[3], fr[4] == 1.0F, fr[5], fr[6], fr[7], fr[8],
                tick, v.length / 32, h.hex());
            StringBuilder first = new StringBuilder();
            for (int k = 0; k < Math.min(v.length, 32 * 8); k++) {
                first.append(String.format("%02x", v[k] & 0xFF));
            }

            line("first", first.length() == 0 ? "-" : first.toString());
        }
    }

    /** SnowFall's map of columns as the camera walks, and its flakes' motion frame by frame. */
    static void snow() throws Exception {
        // Where snowy and other biomes meet near the world's origin, at seed 42: the first 5 x 5 chunks with both.
        level = buildLevel(0, 0);
        int ox = 0;
        int oz = 0;
        search:
        for (int r = 0; r < 200; r++) {
            for (int k = 0; k < 8; k++) {
                int cx = (int)Math.round(r * 3 * Math.cos(k * Math.PI / 4));
                int cz = (int)Math.round(r * 3 * Math.sin(k * Math.PI / 4));
                int snowy = 0;
                for (int i = -2; i <= 2; i++) {
                    for (int j = -2; j <= 2; j++) {
                        snowy += level.getBiomeSource().getBiome((cx + i) * 16 + 8, (cz + j) * 16 + 8).isSnowCovered() ? 1 : 0;
                    }
                }

                if (snowy >= 6 && snowy <= 19) {
                    ox = cx * 16;
                    oz = cz * 16;
                    break search;
                }
            }
        }

        level = buildLevel(ox, oz);
        level.setRainLevel(1.0F);
        line("snow", ox, oz);
        Class<?> snowClass = Class.forName("net.minecraft.client.renderer.SnowFall");
        Constructor<?> c = snowClass.getDeclaredConstructor();
        c.setAccessible(true);
        Object snow = c.newInstance();
        Method tick = snowClass.getDeclaredMethod("tick", Level.class, double.class, double.class);
        tick.setAccessible(true);
        Method render = snowClass.getDeclaredMethod("render", Level.class, Atmosphere.class, double.class, double.class,
            double.class, float.class, float.class, boolean.class);
        render.setAccessible(true);
        for (int t = 0; t < 70; t++) {
            double x = ox + 8.5 + t * 0.9 - 30.0;
            double z = oz + 8.5 + t * 0.45 - 12.0;
            tick.invoke(snow, level, x, z);
            ByteBuffer columns = (ByteBuffer)get(snow, snowClass, "columns");
            long[] held = (long[])get(snow, snowClass, "held");
            Hash hc = new Hash();
            for (int k = 0; k < 64 * 64 * 2; k++) {
                hc.b(columns == null ? 0 : columns.get(k));
            }

            Hash hh = new Hash();
            for (long v : held) {
                hh.l(v);
            }

            line("st", t, x, z, get(snow, snowClass, "snowyColumns"), hc.hex(), hh.hex());
        }

        // The flakes' motion: the clock moves on frame by frame, with jumps the snow does not follow.
        long[] times = {1000, 1000, 1001, 1003, 1003, 1010, 1100, 1101, 5000, 5000, 5002};
        float[] as = {0.0F, 0.5F, 0.25F, 0.9F, 0.95F, 0.1F, 0.0F, 0.5F, 0.3F, 0.7F, 0.2F};
        for (int i = 0; i < times.length; i++) {
            float wx = 0.2F + i * 0.05F;
            float wz = -0.1F + i * 0.03F;
            float strength = 0.3F + i * 0.06F;
            float angle = 0.2F * i;
            Atmosphere atm = atmosphere(wx, wz, strength, angle, 5 + i);
            level.setTime(times[i]);
            double x = ox + 8.5 + i;
            double z = oz + 8.5 - i;
            render.invoke(snow, level, atm, x, 70.0, z, as[i], 0.0F, true);
            double[] fallen = (double[])get(snow, snowClass, "fallen");
            double[] turned = (double[])get(snow, snowClass, "turned");
            double[] eddies = (double[])get(snow, snowClass, "eddies");
            Hash h = new Hash();
            for (double v : fallen) {
                h.d(v);
            }

            for (double v : turned) {
                h.d(v);
            }

            line("sf", times[i], as[i], x, z, wx, wz, strength, angle, 5 + i, fallen[0], fallen[15], turned[1], eddies[0], eddies[1], eddies[2], get(snow, snowClass, "carriedX"),
                get(snow, snowClass, "carriedZ"), h.hex());
        }
    }

    // ------------------------------------------------------------------------------------------------ bench

    static void bench(int count, int ticks) throws Exception {
        level = buildLevel(0, 0);
        Wind wind = new Wind();
        engine = engine(level, wind);
        mc.particleEngine = engine;
        renderer = levelRenderer(level);
        level.addListener(new Listener(renderer));
        resetRandoms();
        cameraEntity = camera(0.5, 65.62, 0.5);
        mc.cameraTargetPlayer = cameraEntity;
        Random r = new Random(99L);
        String[] kinds = {"smoke", "flame", "leaf", "explode", "snowshovel", "reddust", "splash", "largesmoke"};
        int made = 0;
        while (made < count) {
            for (int i = 0; i < 10 && made < count; i++, made++) {
                String k = kinds[made % kinds.length];
                double x = -8.0 + r.nextDouble() * 16.0;
                double z = -8.0 + r.nextDouble() * 16.0;
                renderer.addParticle(k, x, 64.2 + r.nextDouble() * 6.0, z, 0.0, 0.0, 0.0);
            }

            if (made % 400 == 0) {
                engine.destroy(-16 + (made / 400 % 12) * 2, 64, 14, 1, 0);
            }
        }

        // Particles last a few seconds: the bench keeps the count up as they go, as a busy scene does.
        long[] timed = new long[ticks];
        int warm = 200;
        for (int t = 0; t < warm + ticks; t++) {
            tickWind(wind, 0.6F, 0.5F + t * 0.01F);
            int now = 0;
            for (List<Particle> l : layers(engine)) {
                now += l.size();
            }

            for (int i = now; i < count; i++) {
                String k = kinds[i % kinds.length];
                renderer.addParticle(k, -8.0 + r.nextDouble() * 16.0, 64.2 + r.nextDouble() * 6.0, -8.0 + r.nextDouble() * 16.0, 0.0,
                    0.0, 0.0);
            }

            // The game's loop empties the pools of temporary boxes and vectors every frame (Minecraft.run).
            net.minecraft.world.phys.AABB.resetPool();
            Vec3.resetPool();
            long start = System.nanoTime();
            engine.tick();
            if (t >= warm) {
                timed[t - warm] = System.nanoTime() - start;
            }
        }

        java.util.Arrays.sort(timed);
        long sum = 0;
        for (long v : timed) {
            sum += v;
        }

        int alive = 0;
        for (List<Particle> l : layers(engine)) {
            alive += l.size();
        }

        line("bench", count, ticks, "mean_ms", String.format(java.util.Locale.ROOT, "%.3f", sum / 1e6 / ticks), "median_ms",
            String.format(java.util.Locale.ROOT, "%.3f", timed[ticks / 2] / 1e6), "ns_per_particle_tick",
            String.format(java.util.Locale.ROOT, "%.1f", (double)sum / ticks / alive), "(of " + alive + " particles at the end)");
    }

    public static void main(String[] args) throws Exception {
        // The game's classes print as they load: not part of the data.
        java.io.PrintStream real = System.out;
        System.setOut(new java.io.PrintStream(java.io.OutputStream.nullOutputStream()));
        setUp();
        switch (args[0]) {
            case "particles":
                particles();
                cap();
                web();
                stream();
                break;
            case "weather":
                wind();
                localWind();
                rain();
                snow();
                break;
            case "bench":
                bench(args.length > 1 ? Integer.parseInt(args[1]) : 4000, args.length > 2 ? Integer.parseInt(args[2]) : 400);
                break;
            default:
                throw new IllegalArgumentException(args[0]);
        }

        real.print(out);
        real.flush();
    }
}
