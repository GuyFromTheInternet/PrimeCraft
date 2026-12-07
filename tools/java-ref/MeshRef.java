import java.io.FileOutputStream;
import java.io.OutputStream;
import java.io.OutputStreamWriter;
import java.io.PrintStream;
import java.io.Writer;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.zip.GZIPOutputStream;
import net.minecraft.client.Minecraft;
import net.minecraft.client.Options;
import net.minecraft.client.renderer.GameRenderer;
import net.minecraft.client.renderer.TileRenderer;
import net.minecraft.client.renderer.terrain.BiomeCache;
import net.minecraft.client.renderer.terrain.QuadSlicer;
import net.minecraft.client.renderer.terrain.SectionMesh;
import net.minecraft.client.renderer.terrain.SectionMesher;
import net.minecraft.client.renderer.terrain.SectionSnapshot;
import net.minecraft.client.renderer.terrain.TileCopies;
import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.FoliageColor;
import net.minecraft.world.level.GrassColor;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.biome.BiomeSource;
import net.minecraft.world.level.chunk.ChunkSource;
import net.minecraft.world.level.chunk.LevelChunk;
import net.minecraft.world.level.dimension.Dimension;
import net.minecraft.world.level.levelgen.synth.PerlinSimplexNoise;
import net.minecraft.world.level.tile.Tile;
import util.ProgressListener;

/**
 * Reference data from the Java PrimeCraft for WP14's parity tests (crates/render/tests/), and its speed.
 *
 *   JAVA="C:/Program Files/Java/jdk-25/bin/java.exe"
 *   L=D:/Downoloads/MinecraftMod/libraries/org/lwjgl/lwjgl/3.4.3
 *   CP="D:/Downoloads/MinecraftMod/minecraft/bin;$L/lwjgl-3.4.3.jar;$L/lwjgl-3.4.3-natives-windows.jar"
 *   "$JAVA" -cp "$CP" tools/java-ref/MeshRef.java icons > crates/render/src/terrain/block_textures.in
 *
 * "icons" prints the names Tile.registerAllIcons registers on the block atlas, in order, as a Rust array's items.
 *
 *   "$JAVA" -cp "$CP" tools/java-ref/MeshRef.java mesh crates/render/tests/data/meshes.txt.gz
 *
 * "mesh" makes a test world of 3 x 3 chunks (layout below), builds every section of its lower half with the Java
 * SectionMesher under several settings, and writes the world and what was built: for each block handed to the block
 * renderer, its id, layer, vertex count and a short hash of its vertices; for each section, its layers' hashes, flags, visibility and QuadSlicer's groups.
 * Textures are the made-up grid above, the grass and foliage colour maps made-up pixels (see colormapPixel), the
 * biomes those of seed 42. The Rust test (crates/render/tests/mesh_parity.rs) builds the same world and compares.
 *
 *   cargo run -p pc-render --release --example mesh_bench -- --write target/meshbench/chunks.gz
 *   "$JAVA" -Xmx4g -cp "$CP" tools/java-ref/MeshRef.java speed target/meshbench/chunks.gz [rounds] [threads]
 *
 * "speed" times the Java SectionMesher and QuadSlicer on the chunks the Rust mesh_bench example wrote (seed 42's
 * terrain before population, lit down each column): every section with all its neighbours copied first, then built
 * over and over on one thread, then on many, each thread its own share of the copies, as mesh_bench does.
 *
 * Keep this file ASCII. Nothing here starts the game or a window. The Tesselator keeps its vertices in memory from
 * LWJGL, which needs only its jar and natives on the class path, not a GL context.
 */
public class MeshRef {
    /** An icon at its place in a made-up 32 x 32 grid of icons: the n-th name registered is cell n. */
    static class GridIcon implements Icon {
        final String name;
        final float u0;
        final float u1;
        final float v0;
        final float v1;

        GridIcon(String name, int cell) {
            this.name = name;
            float cx = cell % 32;
            float cy = cell / 32;
            this.u0 = cx / 32.0F;
            this.u1 = (cx + 1.0F) / 32.0F;
            this.v0 = cy / 32.0F;
            this.v1 = (cy + 1.0F) / 32.0F;
        }

        public String getName() {
            return this.name;
        }

        public int getWidth() {
            return 16;
        }

        public int getHeight() {
            return 16;
        }

        public float getU0() {
            return this.u0;
        }

        public float getU1() {
            return this.u1;
        }

        public float getV0() {
            return this.v0;
        }

        public float getV1() {
            return this.v1;
        }

        /** As AtlasSprite.getU. */
        public float getU(double offset) {
            return this.u0 + (float)((double)(this.u1 - this.u0) * offset / 16.0);
        }

        public float getV(double offset) {
            return this.v0 + (float)((double)(this.v1 - this.v0) * offset / 16.0);
        }
    }

    static class GridRegister implements IconRegister {
        final Map<String, Icon> icons = new HashMap<>();
        final List<String> order = new ArrayList<>();
        final Icon missing = new GridIcon("<missing>", 32 * 32 - 1);

        public Icon registerIcon(String name) {
            Icon icon = this.icons.get(name);
            if (icon == null) {
                icon = new GridIcon(name, this.order.size());
                this.icons.put(name, icon);
                this.order.add(name);
            }

            return icon;
        }

        public Icon getMissingIcon() {
            return this.missing;
        }
    }

    static GridRegister blockIcons;

    public static void main(String[] args) throws Exception {
        // Class loading prints counts of achievements and recipes; keep them out of the data.
        PrintStream stdout = System.out;
        System.setOut(new PrintStream(OutputStream.nullOutputStream()));
        Tile.tiles[1].getClass();
        Item.items[256].getClass();
        System.setOut(stdout);
        blockIcons = new GridRegister();
        Tile.registerAllIcons(blockIcons);

        String mode = args.length > 0 ? args[0] : "";
        if (mode.equals("mesh")) {
            mesh(args[1]);
        } else if (mode.equals("speed")) {
            int rounds = args.length > 2 ? Integer.parseInt(args[2]) : 5;
            int threads = args.length > 3 ? Integer.parseInt(args[3]) : Runtime.getRuntime().availableProcessors();
            speed(args[1], rounds, threads);
        } else if (mode.equals("icons")) {
            StringBuilder sb = new StringBuilder("[\n");
            for (String name : blockIcons.order) {
                sb.append("    \"").append(name).append("\",\n");
            }

            sb.append("]\n");
            System.out.print(sb);
        } else {
            throw new IllegalArgumentException("mode: icons | mesh <out.gz> | speed <chunks.gz> [rounds] [threads]");
        }
    }

    // ------------------------------------------------------------------------------------------------ the test world

    static final long SEED = 42L;
    static final int SKY_DARKEN = 3;
    static final int CHUNKS = 3;
    static final int SECTIONS_UP = 4;
    static sun.misc.Unsafe unsafe;
    static Options options;

    /** The made-up light everywhere, 0 to 15: sky light with salt 0, block light with salt 1234567. */
    static int lightAt(int x, int y, int z, int salt) {
        int h = x * 73856093 ^ y * 19349663 ^ z * 83492791 ^ salt;
        h *= 0x27D4EB2D;
        h ^= h >>> 15;
        return h & 15;
    }

    /** A made-up colour map pixel: every index its own colour, so a wrong look-up shows. */
    static int colormapPixel(int i, int salt) {
        int h = (i + salt) * -1640531535;
        h ^= h >>> 15;
        h *= 0x2C1B3C6D;
        h ^= h >>> 12;
        return h & 0xFFFFFF;
    }

    /**
     * A game that is never started, made without running a constructor (Unsafe.allocateInstance): only there to hold
     * the options Minecraft.useAmbientOcclusion() reads.
     */
    static final class NoGame extends Minecraft {
        NoGame() {
            super(0, 0, false);
        }

        public void onCrash(net.minecraft.client.CrashReport crashReport) {
        }
    }

    static class Chunks implements ChunkSource {
        final Map<Long, LevelChunk> chunks = new HashMap<>();

        static long key(int x, int z) {
            return (long)x << 32 | z & 0xFFFFFFFFL;
        }

        public boolean hasChunk(int x, int z) {
            return this.chunks.containsKey(key(x, z));
        }

        public LevelChunk getChunk(int x, int z) {
            return this.chunks.get(key(x, z));
        }

        public LevelChunk create(int x, int z) {
            return this.getChunk(x, z);
        }

        public void postProcess(ChunkSource parent, int x, int z) {
        }

        public boolean save(boolean force, ProgressListener progressListener) {
            return true;
        }

        public boolean tick() {
            return false;
        }

        public boolean shouldSave() {
            return false;
        }

        public String gatherStats() {
            return "";
        }
    }

    static void set(Object target, Class<?> owner, String name, Object value) throws Exception {
        Field f = owner.getDeclaredField(name);
        f.setAccessible(true);
        f.set(target, value);
    }

    /** A level with nothing but its chunks, its sky's darkening and its dimension's brightness ramp. */
    static Level level(Chunks chunks) throws Exception {
        Level level = (Level)unsafe.allocateInstance(Level.class);
        Dimension dimension = Dimension.getNew(0);
        Method ramp = Dimension.class.getDeclaredMethod("updateLightRamp");
        ramp.setAccessible(true);
        ramp.invoke(dimension);
        set(level, Level.class, "dimension", dimension);
        set(level, Level.class, "chunkSource", chunks);
        level.skyDarken = SKY_DARKEN;
        return level;
    }

    static BiomeSource biomeSource(long seed) throws Exception {
        Constructor<BiomeSource> c = BiomeSource.class.getDeclaredConstructor();
        c.setAccessible(true);
        BiomeSource s = c.newInstance();
        set(s, BiomeSource.class, "temperatureMap", new PerlinSimplexNoise(new Random(seed * 9871L), 4));
        set(s, BiomeSource.class, "downfallMap", new PerlinSimplexNoise(new Random(seed * 39811L), 4));
        set(s, BiomeSource.class, "noiseMap", new PerlinSimplexNoise(new Random(seed * 543321L), 2));
        return s;
    }

    static void settings(boolean fancy, boolean smooth, boolean anaglyph) {
        TileRenderer.fancyGraphics = fancy;
        Tile.leaves.setFancy(fancy);
        GameRenderer.anaglyph3d = anaglyph;
        options.ambientOcclusion = smooth;
        TileCopies.invalidate();
    }

    static void setUp() throws Exception {
        Field f = sun.misc.Unsafe.class.getDeclaredField("theUnsafe");
        f.setAccessible(true);
        unsafe = (sun.misc.Unsafe)f.get(null);
        Minecraft mc = (Minecraft)unsafe.allocateInstance(NoGame.class);
        options = (Options)unsafe.allocateInstance(Options.class);
        mc.options = options;
        Field instance = Minecraft.class.getDeclaredField("instance");
        instance.setAccessible(true);
        instance.set(null, mc);
        int[] grass = new int[65536];
        int[] foliage = new int[65536];
        for (int i = 0; i < 65536; i++) {
            grass[i] = colormapPixel(i, 0);
            foliage[i] = colormapPixel(i, 77777);
        }

        GrassColor.init(grass);
        FoliageColor.init(foliage);
    }

    static LevelChunk emptyChunk(Level level, int cx, int cz) {
        LevelChunk c = new LevelChunk(level, new byte[32768], cx, cz);
        return c;
    }

    /**
     * Whether a block in this state leaves its shape as the last block of its kind drawn on the same thread left it:
     * a button facing no side. Java's own builds then differ by thread; the Rust port draws it with the block's own
     * shape. Such states are left out of the test world.
     */
    static boolean leavesShape(int id, int data) {
        return id == 77 && ((data & 7) < 1 || (data & 7) > 4);
    }

    /** Every block id and data the block renderer gets to see, in order, but for those that make it throw alone. */
    static List<int[]> kinds(List<String> throwing) throws Exception {
        List<int[]> kinds = new ArrayList<>();
        BiomeCache biomes = new BiomeCache(biomeSource(SEED));
        for (int id = 1; id < 256; id++) {
            if (Tile.tiles[id] == null) {
                continue;
            }

            for (int data = 0; data < 16; data++) {
                if (leavesShape(id, data)) {
                    continue;
                }

                Chunks chunks = new Chunks();
                Level level = level(chunks);
                LevelChunk c = emptyChunk(level, 0, 0);
                chunks.chunks.put(Chunks.key(0, 0), c);
                c.blocks[8 << 11 | 8 << 7 | 8] = (byte)id;
                c.data.set(8, 8, 8, data);
                try {
                    SectionSnapshot snapshot = new SectionSnapshot();
                    snapshot.capture(level, 0, 0, 0, biomes);
                    SectionMesh mesh = new SectionMesher().build(snapshot, 0, 0, 0, TileCopies.generation());
                    mesh.free();
                    kinds.add(new int[]{id, data});
                } catch (Throwable t) {
                    throwing.add(id + " " + data + " " + t.getClass().getSimpleName());
                }
            }
        }

        return kinds;
    }

    /** The ids of a family of blocks that go together, for the scenes of the top section. */
    static final int[][] FAMILIES = {
        {8, 9, 10, 11, 1, 20, 79},
        {85, 1, 20, 18, 4},
        {27, 28, 66, 1, 1, 3},
        {55, 75, 76, 93, 94, 69, 77, 1, 1},
        {53, 67, 44, 43, 1, 5},
        {18, 17, 20, 18, 2},
        {64, 71, 1, 96, 65},
        {59, 83, 81, 6, 37, 38, 31, 32, 12, 3, 2, 60, 39, 40, 78},
        {29, 33, 34, 1, 23, 61, 62, 54, 58},
        {26, 78, 79, 90, 49, 51, 87, 88, 89, 91, 86, 92},
    };

    static void mesh(String out) throws Exception {
        setUp();
        List<String> throwing = new ArrayList<>();
        settings(true, true, false);
        List<int[]> kinds = kinds(throwing);
        Map<Integer, List<int[]>> byId = new HashMap<>();
        for (int[] k : kinds) {
            byId.computeIfAbsent(k[0], key -> new ArrayList<>()).add(k);
        }

        // The layout. Sections 0 and 1: every kind on its own, three blocks apart, rows of 16 by 16, a layer every
        // four blocks up. Section 2: any kind at random, two in five places. Section 3: in each chunk a family of
        // blocks that go together, at random, one in two places. Light: sky and block light at random everywhere.
        Random random = new Random(12345L);
        Chunks chunks = new Chunks();
        Level level = level(chunks);
        for (int cx = 0; cx < CHUNKS; cx++) {
            for (int cz = 0; cz < CHUNKS; cz++) {
                chunks.chunks.put(Chunks.key(cx, cz), emptyChunk(level, cx, cz));
            }
        }

        int k = 0;
        for (int[] kind : kinds) {
            int x = 1 + 3 * (k % 16);
            int z = 1 + 3 * (k / 16 % 16);
            int y = 2 + 4 * (k / 256);
            put(chunks, x, y, z, kind[0], kind[1]);
            k++;
        }

        for (int x = 0; x < 16 * CHUNKS; x++) {
            for (int z = 0; z < 16 * CHUNKS; z++) {
                for (int y = 32; y < 48; y++) {
                    if (random.nextInt(5) < 2) {
                        int[] kind = kinds.get(random.nextInt(kinds.size()));
                        put(chunks, x, y, z, kind[0], kind[1]);
                    }
                }
            }
        }

        for (int cx = 0; cx < CHUNKS; cx++) {
            for (int cz = 0; cz < CHUNKS; cz++) {
                int[] family = FAMILIES[cx * CHUNKS + cz];
                for (int x = cx * 16; x < cx * 16 + 16; x++) {
                    for (int z = cz * 16; z < cz * 16 + 16; z++) {
                        for (int y = 48; y < 64; y++) {
                            if (random.nextInt(2) == 0) {
                                List<int[]> of = byId.get(family[random.nextInt(family.length)]);
                                if (of != null) {
                                    int[] kind = of.get(random.nextInt(of.size()));
                                    put(chunks, x, y, z, kind[0], kind[1]);
                                }
                            }
                        }
                    }
                }
            }
        }

        for (LevelChunk c : chunks.chunks.values()) {
            for (int x = 0; x < 16; x++) {
                for (int z = 0; z < 16; z++) {
                    for (int y = 0; y < 128; y++) {
                        c.skyLight.set(x, y, z, lightAt(c.x * 16 + x, y, c.z * 16 + z, 0));
                        c.blockLight.set(x, y, z, lightAt(c.x * 16 + x, y, c.z * 16 + z, 1234567));
                    }
                }
            }
        }

        try (Writer w = new OutputStreamWriter(new GZIPOutputStream(new FileOutputStream(out)), StandardCharsets.US_ASCII)) {
            w.write("meshref 1\n");
            w.write("seed " + SEED + "\n");
            w.write("skydarken " + SKY_DARKEN + "\n");
            StringBuilder ramp = new StringBuilder("ramp");
            for (float f : level.dimension.brightnessRamp) {
                ramp.append(' ').append(Integer.toHexString(Float.floatToRawIntBits(f)));
            }

            w.write(ramp + "\n");
            for (String t : throwing) {
                w.write("throws " + t + "\n");
            }

            for (int cx = 0; cx < CHUNKS; cx++) {
                for (int cz = 0; cz < CHUNKS; cz++) {
                    LevelChunk c = chunks.getChunk(cx, cz);
                    w.write("chunk " + cx + " " + cz + " " + hex(c.blocks) + " " + hex(c.data.data) + "\n");
                }
            }

            boolean[][] settings = {
                {true, true, false}, {false, true, false}, {true, false, false}, {false, false, false}, {true, true, true}
            };
            BiomeCache biomes = new BiomeCache(biomeSource(SEED));
            SectionSnapshot snapshot = new SectionSnapshot();
            QuadSlicer slicer = new QuadSlicer();
            for (boolean[] s : settings) {
                settings(s[0], s[1], s[2]);
                boolean trace = s[0] && s[1] && !s[2];
                w.write("settings " + b(s[0]) + " " + b(s[1]) + " " + b(s[2]) + " " + b(trace) + "\n");
                SectionMesher mesher = new SectionMesher();
                List<int[]> blocks = new ArrayList<>();
                mesher.trace = (x, y, z, id, layer, before, after) -> blocks.add(new int[]{x, y, z, id, layer, before, after});
                for (int sx = 0; sx < CHUNKS; sx++) {
                    for (int sz = 0; sz < CHUNKS; sz++) {
                        for (int sy = 0; sy < SECTIONS_UP; sy++) {
                            blocks.clear();
                            snapshot.capture(level, sx, sy, sz, biomes);
                            SectionMesh mesh = mesher.build(snapshot, sx * 16, sy * 16, sz * 16, TileCopies.generation());
                            w.write("section " + sx + " " + sy + " " + sz + "\n");
                            if (trace) {
                                for (int[] t : blocks) {
                                    ByteBuffer data = mesh.layers[t[4]].data;
                                    // Id, layer, vertices built, and the low 16 bits of their hash: enough to find the first
                                    // block where two builds part; the layers' whole hashes are the check.
                                    w.write("b " + t[3] + " " + t[4] + " " + (t[6] - t[5]) + " "
                                        + Integer.toHexString(fnv32(data, t[5] * 32, t[6] * 32) & 0xFFFF) + "\n");
                                }
                            }

                            StringBuilder line = new StringBuilder("mesh");
                            line.append(' ').append(b(mesh.rendered[0])).append(' ').append(b(mesh.rendered[1]));
                            for (int l = 0; l < 2; l++) {
                                line.append(' ').append(mesh.layers[l] == null ? 0 : mesh.layers[l].vertexCount);
                            }

                            for (int l = 0; l < 2; l++) {
                                line.append(' ').append(layerHash(mesh, l));
                            }

                            line.append(' ').append(Long.toHexString(mesh.visibility));
                            line.append(' ').append(b(mesh.touchedSky)).append(' ').append(mesh.misses);
                            long solid = 0xcbf29ce484222325L;
                            if (mesh.solid != null) {
                                for (boolean q : mesh.solid) {
                                    solid = (solid ^ (q ? 1 : 0)) * 0x100000001b3L;
                                }
                            }

                            line.append(' ').append(Long.toHexString(solid));
                            w.write(line + "\n");
                            slicer.slice(mesh);
                            StringBuilder sliced = new StringBuilder("sliced ").append(layerHash(mesh, 0));
                            if (mesh.slots == null) {
                                sliced.append(" none");
                            } else {
                                for (float f : mesh.bounds) {
                                    sliced.append(' ').append(Integer.toHexString(Float.floatToRawIntBits(f)));
                                }

                                for (int slot : mesh.slots) {
                                    sliced.append(' ').append(slot);
                                }
                            }

                            w.write(sliced + "\n");
                            mesh.free();
                        }
                    }
                }

                mesher.free();
            }

            w.write("end\n");
            slicer.free();
        }

        System.err.println("kinds " + kinds.size() + ", throwing alone " + throwing.size());
    }

    static void speed(String in, int rounds, int threads) throws Exception {
        setUp();
        settings(true, true, false);
        Chunks chunks = new Chunks();
        Level level = level(chunks);
        int radius = 0;
        try (java.io.DataInputStream d = new java.io.DataInputStream(new java.io.BufferedInputStream(
            new java.util.zip.GZIPInputStream(new java.io.FileInputStream(in))))) {
            while (true) {
                int cx;
                try {
                    cx = d.readInt();
                } catch (java.io.EOFException e) {
                    break;
                }

                int cz = d.readInt();
                byte[] blocks = new byte[32768];
                d.readFully(blocks);
                LevelChunk c = new LevelChunk(level, blocks, cx, cz);
                d.readFully(c.data.data);
                d.readFully(c.skyLight.data);
                d.readFully(c.blockLight.data);
                chunks.chunks.put(Chunks.key(cx, cz), c);
                radius = Math.max(radius, Math.abs(cx));
            }
        }

        BiomeCache biomes = new BiomeCache(biomeSource(SEED));
        List<SectionSnapshot> snapshots = new ArrayList<>();
        List<int[]> origins = new ArrayList<>();
        long start = System.nanoTime();
        for (int x = 1 - radius; x < radius; x++) {
            for (int z = 1 - radius; z < radius; z++) {
                for (int y = 0; y < 8; y++) {
                    SectionSnapshot s = new SectionSnapshot();
                    s.capture(level, x, y, z, biomes);
                    snapshots.add(s);
                    origins.add(new int[]{x * 16, y * 16, z * 16});
                }
            }
        }

        double copy = (System.nanoTime() - start) / 1.0E9;
        int n = snapshots.size();
        System.out.printf("%d sections copied in %.1f ms: %.1f us each%n", n, copy * 1e3, copy * 1e6 / n);
        SectionMesher mesher = new SectionMesher();
        QuadSlicer slicer = new QuadSlicer();
        long quads = 0;
        // Three rounds unmeasured, for the JIT.
        for (int r = 0; r < 3; r++) {
            quads = 0;
            for (int i = 0; i < n; i++) {
                int[] o = origins.get(i);
                SectionMesh mesh = mesher.build(snapshots.get(i), o[0], o[1], o[2], TileCopies.generation());
                for (int l = 0; l < 2; l++) {
                    quads += mesh.layers[l] == null ? 0 : mesh.layers[l].vertexCount / 4;
                }

                slicer.slice(mesh);
                mesh.free();
            }
        }

        System.out.printf("%d quads, %.0f a section%n", quads, (double)quads / n);
        start = System.nanoTime();
        for (int r = 0; r < rounds; r++) {
            for (int i = 0; i < n; i++) {
                int[] o = origins.get(i);
                SectionMesh mesh = mesher.build(snapshots.get(i), o[0], o[1], o[2], TileCopies.generation());
                slicer.slice(mesh);
                mesh.free();
            }
        }

        double one = (System.nanoTime() - start) / 1.0E9;
        double built = (double)n * rounds;
        System.out.printf("1 thread: %.0f sections a second, %.1f us each, %.1f M quads a second%n",
            built / one, one * 1e6 / built, quads * rounds / one / 1e6);
        mesher.free();
        Thread[] workers = new Thread[threads];
        for (int t = 0; t < threads; t++) {
            final int share = t;
            workers[t] = new Thread(() -> {
                SectionMesher m = new SectionMesher();
                QuadSlicer q = new QuadSlicer();
                for (int r = 0; r < rounds; r++) {
                    for (int i = share; i < n; i += threads) {
                        int[] o = origins.get(i);
                        SectionMesh mesh = m.build(snapshots.get(i), o[0], o[1], o[2], TileCopies.generation());
                        q.slice(mesh);
                        mesh.free();
                    }
                }

                m.free();
                q.free();
            });
        }

        // Timed from the threads' start: the JIT is warm from the rounds above; each thread copies the blocks once.
        start = System.nanoTime();
        for (Thread w : workers) {
            w.start();
        }

        for (Thread w : workers) {
            w.join();
        }

        double all = (System.nanoTime() - start) / 1.0E9;
        System.out.printf("%d threads: %.0f sections a second, %.2fx one thread%n", threads, built / all, one / all);
        slicer.free();
    }

    static void put(Chunks chunks, int x, int y, int z, int id, int data) {
        LevelChunk c = chunks.getChunk(x >> 4, z >> 4);
        c.blocks[(x & 15) << 11 | (z & 15) << 7 | y] = (byte)id;
        c.data.set(x & 15, y, z & 15, data);
    }

    static String b(boolean v) {
        return v ? "1" : "0";
    }

    static String hex(byte[] bytes) {
        char[] digits = "0123456789abcdef".toCharArray();
        char[] out = new char[bytes.length * 2];
        for (int i = 0; i < bytes.length; i++) {
            out[2 * i] = digits[bytes[i] >> 4 & 15];
            out[2 * i + 1] = digits[bytes[i] & 15];
        }

        return new String(out);
    }

    static int fnv32(ByteBuffer data, int from, int to) {
        int h = 0x811c9dc5;
        for (int i = from; i < to; i++) {
            h = (h ^ (data.get(i) & 0xFF)) * 0x01000193;
        }

        return h;
    }

    static String layerHash(SectionMesh mesh, int l) {
        if (mesh.layers[l] == null) {
            return "0";
        }

        ByteBuffer data = mesh.layers[l].data;
        long h = 0xcbf29ce484222325L;
        for (int i = 0; i < mesh.layers[l].vertexCount * 32; i++) {
            h = (h ^ (data.get(i) & 0xFF)) * 0x100000001b3L;
        }

        return Long.toHexString(h);
    }
}
