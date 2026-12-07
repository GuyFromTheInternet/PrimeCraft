import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.zip.GZIPOutputStream;
import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LightLayer;
import net.minecraft.world.level.chunk.ChunkSource;
import net.minecraft.world.level.chunk.EmptyLevelChunk;
import net.minecraft.world.level.chunk.LevelChunk;
import net.minecraft.world.level.dimension.Dimension;
import net.minecraft.world.level.storage.MemoryLevelStorage;
import net.minecraft.world.level.tile.Tile;

/**
 * Light reference data for WP08 (the light engine) and WP24 (b1.7.3's light in exact runs) from the Java game's
 * classes, for crates/world/tests/light_parity.rs, crates/world/tests/light_b173.rs and
 * crates/worldgen/tests/light_dig_b173.rs, and the Java side of the big-dig measurement.
 *
 *   JAVA="C:/Program Files/Java/jdk-25/bin/java.exe"
 *   CP=D:/Downoloads/MinecraftMod/minecraft/bin
 *   "$JAVA" -cp $CP tools/java-ref/LightRef.java data crates/world/tests/data
 *   "$JAVA" -cp $CP tools/java-ref/LightRef.java dig crates/worldgen/tests/data
 *   "$JAVA" -cp $CP tools/java-ref/LightRef.java bench
 *   "$JAVA" -cp $CP tools/java-ref/LightRef.java gendiff
 *
 * "data" writes light_<scene>.bin.gz and light_<scene>_natural.bin.gz for each scene, each through a .new file
 * renamed at the end. "dig" writes light_dig_b173.txt.gz: b1.7.3's light through the big dig (see digData). "bench"
 * times b1.7.3's relighting of the big dig (RESEARCH.md section 2). "gendiff" counts the blocks population places
 * differently when it reads converged light instead of the light b1.7.3 has at that moment.
 *
 * Each scene is a Level on a chunk source of our own (GenSource) that wraps the dimension's real level source and
 * makes, lights and populates chunks as ServerChunkCache.create does, but only where asked: a chunk that was never
 * made reads as EmptyLevelChunk and is not made on demand. Chunks are made x-major and the light queue is drained
 * after each one, as MinecraftServer.prepareLevel does. Then a list of edits runs in stages.
 *
 * After each stage two states of the light are recorded for the chunks compared:
 * - natural: what b1.7.3 leaves once updateLights() has drained the queue;
 * - settled: b1.7.3's own LightUpdate run to a fixed point. Every column inside the loaded area is asked to update,
 *   both layers, and the queue drained, until a whole pass changes nothing. Then every block of the compared chunks
 *   satisfies LightUpdate's rule with its final neighbours. The natural light is put back before the next stage.
 * The compared chunks lie 16 or more blocks inside the outermost column, which LightUpdate never relights (it needs
 * the chunks a block round a column to be loaded), so nothing there reaches them.
 *
 * The file (big-endian, as DataOutputStream writes):
 *   "PCLIGHT1", UTF scene, int dimension id, long seed,
 *   int loaded cx0 cz0 cx1 cz1, int compared cx0 cz0 cx1 cz1 (inclusive),
 *   for each loaded chunk, x-major: blocks[32768], data[16384] (b1.7.3 layout, after generation and population),
 *   int stages, then for each: UTF name, int ops, each op: byte kind, int x y z tile data,
 *     then for each compared chunk, x-major: long hash of its blocks (FNV-1a 64), heightmap[256], and for sky then
 *     block light: the settled light, either as byte 0 and the whole array[16384] (the first stage), or as byte 1
 *     and a diff from the last stage's settled light; then the natural light as a diff from the settled light.
 *     A diff is an int count, then for each nibble that differs its index (int, x << 11 | z << 7 | y) and value
 *     (byte).
 * Op kinds: 0 setTileAndDataRaw, 1 setTile, 2 setTileAndData, 3 setTileNoUpdate, 4 setDataNoUpdate.
 * Edits use the raw write (no block reactions, which are WP05's) except where the block cannot react.
 *
 * The natural file holds b1.7.3's own light for every loaded chunk, so that a port of b1.7.3's drain can start from
 * it and follow the same stages (WP24). The stages are those of the scene's file, in the same order:
 *   "PCNATUR1", UTF scene,
 *   for each loaded chunk, x-major: heightmap[256], skyLight[16384], blockLight[16384], as generation left them with
 *     the queue drained,
 *   int stages, then for each: UTF name, int boxes queued before the drain, int updateLights() calls the drain took,
 *     then for each loaded chunk, x-major: the heightmap as a byte diff from the last stage's (int count, then int
 *     index and byte value for each byte that differs), then sky and block light as nibble diffs from the last
 *     stage's natural light.
 * Settling between stages does not touch it: the natural light is put back and the queue is empty afterwards.
 *
 * Keep this file ASCII.
 */
public class LightRef {
    // ---- A level on a chunk source that makes only what it is asked for ----------------------------------------

    static long key(int x, int z) {
        return ((long) x << 32) ^ (z & 0xFFFFFFFFL);
    }

    static class GenSource implements ChunkSource {
        Level level;
        ChunkSource levelSource;
        boolean populate = true;
        /** Runs after a new chunk is in and before the chunks round it are populated (gendiff's "lit" variant). */
        java.util.function.BiConsumer<Integer, Integer> beforePopulate;
        final Map<Long, LevelChunk> chunks = new HashMap<>();
        LevelChunk empty;

        public boolean hasChunk(int x, int z) {
            return this.chunks.containsKey(key(x, z));
        }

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

        /** ServerChunkCache.create without storage. */
        public LevelChunk create(int x, int z) {
            LevelChunk c = this.chunks.get(key(x, z));
            if (c != null) {
                return c;
            }
            c = this.levelSource.getChunk(x, z);
            this.chunks.put(key(x, z), c);
            c.lightLava();
            c.relightFacedLights();
            c.load();
            if (!this.populate) {
                c.terrainPopulated = true;
                return c;
            }
            if (this.beforePopulate != null) {
                this.beforePopulate.accept(x, z);
            }
            if (!c.terrainPopulated && this.hasChunk(x + 1, z + 1) && this.hasChunk(x, z + 1) && this.hasChunk(x + 1, z)) {
                this.postProcess(this, x, z);
            }
            if (this.hasChunk(x - 1, z) && !this.getChunk(x - 1, z).terrainPopulated && this.hasChunk(x - 1, z + 1)
                && this.hasChunk(x, z + 1) && this.hasChunk(x - 1, z)) {
                this.postProcess(this, x - 1, z);
            }
            if (this.hasChunk(x, z - 1) && !this.getChunk(x, z - 1).terrainPopulated && this.hasChunk(x + 1, z - 1)
                && this.hasChunk(x, z - 1) && this.hasChunk(x + 1, z)) {
                this.postProcess(this, x, z - 1);
            }
            if (this.hasChunk(x - 1, z - 1) && !this.getChunk(x - 1, z - 1).terrainPopulated
                && this.hasChunk(x - 1, z - 1) && this.hasChunk(x, z - 1) && this.hasChunk(x - 1, z)) {
                this.postProcess(this, x - 1, z - 1);
            }
            return c;
        }

        public void postProcess(ChunkSource parent, int x, int z) {
            LevelChunk c = this.getChunk(x, z);
            if (!c.terrainPopulated) {
                c.terrainPopulated = true;
                this.levelSource.postProcess(parent, x, z);
                c.markUnsaved();
            }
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
            return "LightRef";
        }
    }

    static GenSource nextSource;

    static class RefLevel extends Level {
        GenSource source;

        RefLevel(Dimension dimension, long seed) {
            super(new MemoryLevelStorage(), "ref", dimension, seed);
            // b1.7.3 seeds the level random from the clock, and population's lava springs flow with it (instaTick),
            // so two runs would make different lava. A fixed seed makes every run the same.
            this.random.setSeed(seed);
        }

        protected ChunkSource createChunkSource() {
            this.source = nextSource;
            this.source.level = this;
            this.source.levelSource = this.dimension.createRandomLevelSource();
            return this.source;
        }
    }

    static RefLevel newLevel(int dimension, long seed, boolean populate) {
        nextSource = new GenSource();
        nextSource.populate = populate;
        return new RefLevel(Dimension.getNew(dimension), seed);
    }

    static void drain(Level level) {
        while (level.updateLights()) {
        }
    }

    /** drain, answering how many updateLights() calls it took. */
    static int drainCounting(Level level) {
        int calls = 0;
        do {
            calls++;
        } while (level.updateLights());
        return calls;
    }

    /** Makes the chunks cx0..cx1 by cz0..cz1, x-major, draining the light queue after each. */
    static void generate(RefLevel level, int cx0, int cz0, int cx1, int cz1) {
        for (int cx = cx0; cx <= cx1; cx++) {
            for (int cz = cz0; cz <= cz1; cz++) {
                level.source.create(cx, cz);
                drain(level);
            }
        }
    }

    // ---- Settling ----------------------------------------------------------------------------------------------

    static byte[][] snapshot(RefLevel level) {
        List<LevelChunk> list = new ArrayList<>(level.source.chunks.values());
        byte[][] s = new byte[list.size() * 2][];
        for (int i = 0; i < list.size(); i++) {
            s[i * 2] = list.get(i).skyLight.data.clone();
            s[i * 2 + 1] = list.get(i).blockLight.data.clone();
        }
        return s;
    }

    static void restore(RefLevel level, byte[][] s) {
        List<LevelChunk> list = new ArrayList<>(level.source.chunks.values());
        for (int i = 0; i < list.size(); i++) {
            System.arraycopy(s[i * 2], 0, list.get(i).skyLight.data, 0, s[i * 2].length);
            System.arraycopy(s[i * 2 + 1], 0, list.get(i).blockLight.data, 0, s[i * 2 + 1].length);
        }
    }

    static boolean same(byte[][] a, byte[][] b) {
        for (int i = 0; i < a.length; i++) {
            if (!java.util.Arrays.equals(a[i], b[i])) {
                return false;
            }
        }
        return true;
    }

    /** Runs LightUpdate over every column of the loaded area until a pass changes nothing; returns the passes. */
    static int settle(RefLevel level, int cx0, int cz0, int cx1, int cz1) {
        boolean sky = !level.dimension.hasCeiling;
        for (int pass = 1; ; pass++) {
            byte[][] before = snapshot(level);
            for (int x = cx0 * 16; x < cx1 * 16 + 16; x++) {
                for (int z = cz0 * 16; z < cz1 * 16 + 16; z++) {
                    if (level.hasChunksAt(x, 0, z, 1)) {
                        if (sky) {
                            level.updateLight(LightLayer.Sky, x, 0, z, x, 127, z);
                        }
                        level.updateLight(LightLayer.Block, x, 0, z, x, 127, z);
                    }
                }
                drain(level);
            }
            if (same(before, snapshot(level))) {
                return pass;
            }
            if (pass > 50) {
                throw new IllegalStateException("light does not settle");
            }
        }
    }

    // ---- Scenes ------------------------------------------------------------------------------------------------

    static final int RAW = 0;
    static final int SET_TILE = 1;
    static final int SET_TILE_AND_DATA = 2;
    static final int SET_TILE_NO_UPDATE = 3;
    static final int SET_DATA_NO_UPDATE = 4;

    static class Op {
        final int kind, x, y, z, tile, data;

        Op(int kind, int x, int y, int z, int tile, int data) {
            this.kind = kind;
            this.x = x;
            this.y = y;
            this.z = z;
            this.tile = tile;
            this.data = data;
        }
    }

    static class Stage {
        final String name;
        final List<Op> ops = new ArrayList<>();

        Stage(String name) {
            this.name = name;
        }
    }

    /** Records edits as they are made, so the Rust test can make them again. */
    static class Editor {
        final RefLevel level;
        Stage stage;

        Editor(RefLevel level) {
            this.level = level;
        }

        void op(int kind, int x, int y, int z, int tile, int data) {
            this.stage.ops.add(new Op(kind, x, y, z, tile, data));
            switch (kind) {
                case RAW -> this.level.setTileAndDataRaw(x, y, z, tile, data);
                case SET_TILE -> this.level.setTile(x, y, z, tile);
                case SET_TILE_AND_DATA -> this.level.setTileAndData(x, y, z, tile, data);
                case SET_TILE_NO_UPDATE -> this.level.setTileNoUpdate(x, y, z, tile);
                case SET_DATA_NO_UPDATE -> this.level.setDataNoUpdate(x, y, z, data);
                default -> throw new IllegalArgumentException("op " + kind);
            }
        }

        void raw(int x, int y, int z, int tile) {
            this.op(RAW, x, y, z, tile, 0);
        }

        void raw(int x, int y, int z, int tile, int data) {
            this.op(RAW, x, y, z, tile, data);
        }

        void fill(int x0, int y0, int z0, int x1, int y1, int z1, int tile, int data) {
            for (int x = x0; x <= x1; x++) {
                for (int y = Math.max(0, y0); y <= Math.min(127, y1); y++) {
                    for (int z = z0; z <= z1; z++) {
                        this.op(RAW, x, y, z, tile, data);
                    }
                }
            }
        }

        void hollow(int x0, int y0, int z0, int x1, int y1, int z1, int tile) {
            for (int x = x0; x <= x1; x++) {
                for (int y = y0; y <= y1; y++) {
                    for (int z = z0; z <= z1; z++) {
                        boolean shell = x == x0 || x == x1 || y == y0 || y == y1 || z == z0 || z == z1;
                        this.op(RAW, x, y, z, shell ? tile : 0, 0);
                    }
                }
            }
        }

        /** The y above the highest block that is not air in the column. */
        int top(int x, int z) {
            int y = 127;
            while (y > 0 && this.level.getTile(x, y, z) == 0) {
                y--;
            }
            return y + 1;
        }

        int ground(int x, int z) {
            return this.level.getTopSolidBlock(x, z);
        }
    }

    interface Script {
        void run(Editor e, int x0, int z0, List<Stage> stages);
    }

    static Stage begin(Editor e, List<Stage> stages, String name) {
        Stage s = new Stage(name);
        stages.add(s);
        e.stage = s;
        return s;
    }

    /** The built scenes, on overworld terrain round chunk origin (x0, z0). */
    static void builtScenes(Editor e, int x0, int z0, List<Stage> stages) {
        // A pit open to the sky across the corner of four chunks.
        begin(e, stages, "pit");
        int g = e.ground(x0, z0);
        e.fill(x0 - 3, g - 22, z0 - 3, x0 + 2, 127, z0 + 2, 0, 0);

        // A sealed room of stone standing on the ground, its walls across nothing but air.
        begin(e, stages, "room");
        int rg = Math.max(Math.max(e.top(x0 + 4, z0 + 4), e.top(x0 + 10, z0 + 10)), Math.max(e.top(x0 + 4, z0 + 10), e.top(x0 + 10, z0 + 4)));
        e.hollow(x0 + 4, rg, z0 + 4, x0 + 10, rg + 6, z0 + 10, 1);

        // Lights in the room: a torch, a lit furnace facing in from a wall, a jack-o'-lantern facing in.
        begin(e, stages, "room lights");
        e.raw(x0 + 7, rg + 1, z0 + 7, 50, 5);
        e.raw(x0 + 4, rg + 2, z0 + 7, 62, 5);
        e.raw(x0 + 10, rg + 3, z0 + 6, 91, 1);
        e.raw(x0 + 7, rg + 4, z0 + 4, 91, 0);

        // The torch out, the furnace turned to face the wall, a hole in the roof.
        begin(e, stages, "room opened");
        e.raw(x0 + 7, rg + 1, z0 + 7, 0);
        e.op(SET_DATA_NO_UPDATE, x0 + 4, rg + 2, z0 + 7, 0, 4);
        e.op(SET_TILE, x0 + 7, rg + 6, z0 + 7, 0, 0);
        e.op(SET_TILE, x0 + 8, rg + 6, z0 + 7, 0, 0);

        // A tunnel underground across the border at x0 + 16, with torches, glowstone and lava.
        begin(e, stages, "cave lights");
        int ty = Math.max(12, Math.min(40, e.ground(x0 + 16, z0 + 12) - 20));
        e.fill(x0 + 10, ty, z0 + 11, x0 + 22, ty + 2, z0 + 13, 0, 0);
        e.raw(x0 + 12, ty, z0 + 12, 50, 5);
        e.raw(x0 + 16, ty, z0 + 12, 50, 5);
        e.raw(x0 + 15, ty + 2, z0 + 13, 89);
        e.raw(x0 + 21, ty, z0 + 11, 11);
        e.raw(x0 + 22, ty + 1, z0 + 12, 62, 4);

        // Then a shaft from the surface down into it, and the first torch out.
        begin(e, stages, "cave shaft");
        int sg = e.top(x0 + 19, z0 + 12);
        e.fill(x0 + 19, ty + 3, z0 + 12, x0 + 19, sg, z0 + 12, 0, 0);
        e.raw(x0 + 12, ty, z0 + 12, 0);

        // A canopy of leaves and a roof of glass to the west, with a trunk of leaves through both.
        begin(e, stages, "glass and leaves");
        int lg = e.top(x0 - 8, z0 + 8) + 6;
        e.fill(x0 - 12, lg, z0 + 4, x0 - 4, lg + 1, z0 + 12, 18, 0);
        e.fill(x0 - 13, lg + 4, z0 + 3, x0 - 3, lg + 4, z0 + 13, 20, 0);
        e.fill(x0 - 8, lg - 6, z0 + 8, x0 - 8, lg + 6, z0 + 8, 18, 0);
        e.fill(x0 - 11, lg - 3, z0 + 5, x0 - 11, lg - 1, z0 + 5, 20, 0);

        // Holes in the canopy.
        begin(e, stages, "leaves thinned");
        e.fill(x0 - 10, lg, z0 + 6, x0 - 9, lg + 1, z0 + 7, 0, 0);
        e.raw(x0 - 5, lg, z0 + 11, 0);

        // A pool of still water dug into the ground, a floating column of water, a sheet of ice.
        begin(e, stages, "water");
        int wg = e.ground(x0 - 9, z0 - 9);
        e.fill(x0 - 12, wg - 6, z0 - 12, x0 - 6, wg - 1, z0 - 6, 9, 0);
        e.fill(x0 - 12, wg, z0 - 12, x0 - 6, 127, z0 - 6, 0, 0);
        int cg = e.top(x0 - 3, z0 - 12);
        e.fill(x0 - 3, cg + 4, z0 - 12, x0 - 3, cg + 14, z0 - 12, 9, 0);
        e.fill(x0 - 14, wg + 3, z0 - 4, x0 - 10, wg + 3, z0 - 1, 79, 0);

        // A wall along the border at x0 + 16 with lights on both sides of it, then half the wall gone.
        begin(e, stages, "border wall");
        int bg = e.ground(x0 + 16, z0);
        e.fill(x0 + 16, bg, z0 - 8, x0 + 16, bg + 12, z0 + 8, 1, 0);
        e.fill(x0 + 15, bg + 13, z0 - 8, x0 + 17, bg + 13, z0 + 8, 1, 0);
        e.raw(x0 + 15, bg + 2, z0 - 3, 50, 5);
        e.raw(x0 + 17, bg + 4, z0 + 3, 89);
        e.raw(x0 + 15, bg + 1, z0 + 6, 91, 1);
        begin(e, stages, "border wall opened");
        e.fill(x0 + 16, bg, z0 - 8, x0 + 16, bg + 12, z0 - 1, 0, 0);

        // The top of the world: blocks at y 127 and 126 put in and taken out with setTile, and stone in the air.
        begin(e, stages, "world top");
        e.op(SET_TILE, x0 + 1, 127, z0 - 9, 1, 0);
        e.op(SET_TILE, x0 + 2, 126, z0 - 9, 1, 0);
        e.op(SET_TILE, x0 + 3, 127, z0 - 9, 20, 0);
        e.op(SET_TILE, x0 + 3, 126, z0 - 9, 18, 0);
        e.op(SET_TILE_NO_UPDATE, x0 + 5, 100, z0 - 9, 1, 0);
        e.op(SET_TILE_AND_DATA, x0 + 6, 101, z0 - 9, 1, 0);
        begin(e, stages, "world top cleared");
        e.op(SET_TILE, x0 + 1, 127, z0 - 9, 0, 0);
        e.op(SET_TILE, x0 + 2, 126, z0 - 9, 0, 0);
        e.op(SET_TILE_NO_UPDATE, x0 + 5, 100, z0 - 9, 0, 0);

        // Faced lights in the open, every facing, then each turned and one taken away.
        begin(e, stages, "faced lights");
        for (int d = 0; d < 6; d++) {
            int fy = e.top(x0 + 2 + d * 2, z0 + 13) + 1;
            e.raw(x0 + 2 + d * 2, fy, z0 + 13, 62, d);
            int py = e.top(x0 + 2 + d * 2, z0 + 15) + 1;
            e.raw(x0 + 2 + d * 2, py, z0 + 15, 91, d & 3);
        }
        begin(e, stages, "faced lights turned");
        for (int d = 0; d < 6; d++) {
            int fy = e.top(x0 + 2 + d * 2, z0 + 13) - 1;
            e.op(SET_DATA_NO_UPDATE, x0 + 2 + d * 2, fy, z0 + 13, 0, (d + 3) % 6);
        }
        int py = e.top(x0 + 4, z0 + 15) - 1;
        e.raw(x0 + 4, py, z0 + 15, 0);
    }

    /** Opens the ground above a cave: a shaft from the top to the first air below the ground, and a torch below. */
    static void caveScenes(Editor e, int x0, int z0, List<Stage> stages) {
        begin(e, stages, "shafts");
        int done = 0;
        for (int i = 0; i < 16 && done < 4; i++) {
            int x = x0 - 12 + (i * 7) % 40;
            int z = z0 - 12 + (i * 11) % 40;
            int g = e.ground(x, z);
            int y = g - 2;
            while (y > 4 && e.level.getTile(x, y, z) != 0) {
                y--;
            }
            if (y > 4 && g - y < 30) {
                e.fill(x, y, z, x + 1, 127, z + 1, 0, 0);
                e.raw(x + 1, y, z + 2, 50, 5);
                done++;
            }
        }
        begin(e, stages, "lava");
        for (int i = 0; i < 6; i++) {
            int x = x0 + i * 5 - 12;
            int z = z0 + (i * 9) % 30 - 12;
            e.raw(x, 20 + i * 5, z, 10);
        }
    }

    static void netherScenes(Editor e, int x0, int z0, List<Stage> stages) {
        // Holes in the ceiling with setTile, which works out the height under a ceiling too and writes sky light.
        begin(e, stages, "ceiling");
        for (int y = 127; y >= 100; y--) {
            e.op(SET_TILE, x0 + 3, y, z0 + 3, 0, 0);
            e.op(SET_TILE, x0 + 16, y, z0 + 5, 0, 0);
        }
        e.op(SET_TILE, x0 + 8, 127, z0 + 8, 89, 0);
        begin(e, stages, "glowstone");
        for (int i = 0; i < 8; i++) {
            e.raw(x0 - 10 + i * 4, 40 + i * 6, z0 - 6 + i * 3, 89);
        }
        e.fill(x0 + 4, 60, z0 - 10, x0 + 12, 66, z0 - 2, 0, 0);
        e.raw(x0 + 8, 60, z0 - 6, 91, 2);
    }

    static class Scene {
        final String name;
        final int dimension;
        final long seed;
        final int ccx, ccz;
        final Script script;

        Scene(String name, int dimension, long seed, int ccx, int ccz, Script script) {
            this.name = name;
            this.dimension = dimension;
            this.seed = seed;
            this.ccx = ccx;
            this.ccz = ccz;
            this.script = script;
        }
    }

    static final Scene[] SCENES = {
        new Scene("overworld", 0, 42L, 3, -2, LightRef::builtScenes),
        new Scene("caves", 0, -7046273432161085532L, -6, 11, LightRef::caveScenes),
        new Scene("nether", -1, 42L, 1, 1, LightRef::netherScenes),
    };

    // ---- Output ------------------------------------------------------------------------------------------------

    static long fnv(byte[] b) {
        long h = 0xcbf29ce484222325L;
        for (byte x : b) {
            h ^= x & 0xff;
            h *= 0x100000001b3L;
        }
        return h;
    }

    static int diff(byte[] a, byte[] b) {
        int n = 0;
        for (int i = 0; i < a.length; i++) {
            if ((a[i] & 15) != (b[i] & 15)) {
                n++;
            }
            if ((a[i] >> 4 & 15) != (b[i] >> 4 & 15)) {
                n++;
            }
        }
        return n;
    }

    static void writeScene(Scene scene, File dir) throws IOException {
        RefLevel level = newLevel(scene.dimension, scene.seed, true);
        prevSettled.clear();
        int lx0 = scene.ccx - 2, lz0 = scene.ccz - 2, lx1 = scene.ccx + 2, lz1 = scene.ccz + 2;
        int kx0 = scene.ccx - 1, kz0 = scene.ccz - 1, kx1 = scene.ccx + 1, kz1 = scene.ccz + 1;
        generate(level, lx0, lz0, lx1, lz1);
        naturalLog = new NaturalLog(level, scene.name, lx0, lz0, lx1, lz1);

        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        DataOutputStream out = new DataOutputStream(bytes);
        out.writeBytes("PCLIGHT1");
        out.writeUTF(scene.name);
        out.writeInt(scene.dimension);
        out.writeLong(scene.seed);
        for (int v : new int[]{lx0, lz0, lx1, lz1, kx0, kz0, kx1, kz1}) {
            out.writeInt(v);
        }
        for (int cx = lx0; cx <= lx1; cx++) {
            for (int cz = lz0; cz <= lz1; cz++) {
                LevelChunk c = level.source.chunks.get(key(cx, cz));
                out.write(c.blocks);
                out.write(c.data.data);
            }
        }

        // The stage count goes in once the script has run.
        out.writeInt(0);
        int stageCountPos = bytes.size() - 4;
        int stageCount = writeStage(level, new Stage("generated"), out, kx0, kz0, kx1, kz1, lx0, lz0, lx1, lz1, scene.name);
        // The script edits as it goes; each stage is written when the next begins, and the last at the end.
        StagedEditor staged = new StagedEditor(level, out, kx0, kz0, kx1, kz1, lx0, lz0, lx1, lz1, scene.name);
        scene.script.run(staged, scene.ccx * 16, scene.ccz * 16, staged.stages);
        stageCount += staged.finish();
        out.flush();
        byte[] data = bytes.toByteArray();
        data[stageCountPos] = (byte) (stageCount >>> 24);
        data[stageCountPos + 1] = (byte) (stageCount >>> 16);
        data[stageCountPos + 2] = (byte) (stageCount >>> 8);
        data[stageCountPos + 3] = (byte) stageCount;

        writeGzip(new File(dir, "light_" + scene.name + ".bin.gz"), data);
        writeGzip(new File(dir, "light_" + scene.name + "_natural.bin.gz"), naturalLog.finish());
        naturalLog = null;
    }

    /** Writes data gzipped through a .new file renamed at the end, so a failed run leaves no truncated file. */
    static void writeGzip(File file, byte[] data) throws IOException {
        File tmp = new File(file.getPath() + ".new");
        try (GZIPOutputStream gz = new GZIPOutputStream(new FileOutputStream(tmp))) {
            gz.write(data);
        }
        if (file.exists() && !file.delete()) {
            throw new IOException("cannot replace " + file);
        }
        if (!tmp.renameTo(file)) {
            throw new IOException("cannot rename " + tmp);
        }
        System.err.printf("%s: %d bytes, %d gzipped%n", file.getName(), data.length, file.length());
    }

    /** The scene being written's natural log, which writeStage adds each stage to. */
    static NaturalLog naturalLog;

    /** b1.7.3's own light for every loaded chunk, stage by stage: the natural file (see the class comment). */
    static class NaturalLog {
        final ByteArrayOutputStream head = new ByteArrayOutputStream();
        final ByteArrayOutputStream body = new ByteArrayOutputStream();
        final DataOutputStream out = new DataOutputStream(this.body);
        final RefLevel level;
        final int lx0, lz0, lx1, lz1;
        /** Each loaded chunk's heightmap, sky light and block light as last written, x-major. */
        final List<byte[][]> last = new ArrayList<>();
        int stages;

        NaturalLog(RefLevel level, String scene, int lx0, int lz0, int lx1, int lz1) throws IOException {
            this.level = level;
            this.lx0 = lx0;
            this.lz0 = lz0;
            this.lx1 = lx1;
            this.lz1 = lz1;
            DataOutputStream h = new DataOutputStream(this.head);
            h.writeBytes("PCNATUR1");
            h.writeUTF(scene);
            for (LevelChunk c : this.chunks()) {
                byte[][] now = state(c);
                for (byte[] a : now) {
                    h.write(a);
                }
                this.last.add(now);
            }
            h.flush();
        }

        List<LevelChunk> chunks() {
            List<LevelChunk> list = new ArrayList<>();
            for (int cx = this.lx0; cx <= this.lx1; cx++) {
                for (int cz = this.lz0; cz <= this.lz1; cz++) {
                    list.add(this.level.source.chunks.get(key(cx, cz)));
                }
            }
            return list;
        }

        static byte[][] state(LevelChunk c) {
            return new byte[][]{c.heightmap.clone(), c.skyLight.data.clone(), c.blockLight.data.clone()};
        }

        void stage(String name, int pending, int calls) throws IOException {
            this.out.writeUTF(name);
            this.out.writeInt(pending);
            this.out.writeInt(calls);
            List<LevelChunk> list = this.chunks();
            for (int i = 0; i < list.size(); i++) {
                byte[][] now = state(list.get(i));
                byte[][] was = this.last.get(i);
                int n = 0;
                for (int j = 0; j < 256; j++) {
                    n += was[0][j] != now[0][j] ? 1 : 0;
                }
                this.out.writeInt(n);
                for (int j = 0; j < 256; j++) {
                    if (was[0][j] != now[0][j]) {
                        this.out.writeInt(j);
                        this.out.writeByte(now[0][j]);
                    }
                }
                writeDiff(this.out, was[1], now[1]);
                writeDiff(this.out, was[2], now[2]);
                this.last.set(i, now);
            }
            this.stages++;
        }

        byte[] finish() throws IOException {
            this.out.flush();
            DataOutputStream h = new DataOutputStream(this.head);
            h.writeInt(this.stages);
            h.write(this.body.toByteArray());
            h.flush();
            return this.head.toByteArray();
        }
    }

    /** An editor that writes each stage out when the script begins the next one. */
    static class StagedEditor extends Editor {
        final List<Stage> stages = new ArrayList<>() {
            @Override
            public boolean add(Stage s) {
                StagedEditor.this.flush();
                return super.add(s);
            }
        };
        final DataOutputStream out;
        final int kx0, kz0, kx1, kz1, lx0, lz0, lx1, lz1;
        final String scene;
        int written = 0;
        boolean pending = false;

        StagedEditor(RefLevel level, DataOutputStream out, int kx0, int kz0, int kx1, int kz1, int lx0, int lz0, int lx1, int lz1, String scene) {
            super(level);
            this.out = out;
            this.kx0 = kx0;
            this.kz0 = kz0;
            this.kx1 = kx1;
            this.kz1 = kz1;
            this.lx0 = lx0;
            this.lz0 = lz0;
            this.lx1 = lx1;
            this.lz1 = lz1;
            this.scene = scene;
        }

        void flush() {
            if (this.stage != null) {
                try {
                    this.written += writeStage(this.level, this.stage, this.out, this.kx0, this.kz0, this.kx1, this.kz1, this.lx0, this.lz0, this.lx1, this.lz1, this.scene);
                } catch (IOException ex) {
                    throw new RuntimeException(ex);
                }
                this.stage = null;
            }
        }

        int finish() {
            this.flush();
            return this.written;
        }
    }

    /** Each compared chunk's settled light at the last stage written, by chunk key. */
    static final Map<Long, byte[][]> prevSettled = new HashMap<>();

    /** The nibbles where `to` differs from `from`: a count, then each one's index (int) and value (byte). */
    static void writeDiff(DataOutputStream out, byte[] from, byte[] to) throws IOException {
        int n = diff(from, to);
        out.writeInt(n);
        for (int i = 0; i < from.length * 2; i++) {
            int a = from[i >> 1] >> ((i & 1) * 4) & 15;
            int b = to[i >> 1] >> ((i & 1) * 4) & 15;
            if (a != b) {
                out.writeInt(i);
                out.writeByte(b);
            }
        }
    }

    /** Drains the queue, records the stage's ops and both states of the light, and puts the natural light back. */
    static int writeStage(RefLevel level, Stage stage, DataOutputStream out, int kx0, int kz0, int kx1, int kz1, int lx0, int lz0, int lx1, int lz1, String scene) throws IOException {
        int pending = level.getPendingLightUpdates();
        int calls = drainCounting(level);
        if (naturalLog != null) {
            naturalLog.stage(stage.name, pending, calls);
        }
        out.writeUTF(stage.name);
        out.writeInt(stage.ops.size());
        for (Op op : stage.ops) {
            out.writeByte(op.kind);
            out.writeInt(op.x);
            out.writeInt(op.y);
            out.writeInt(op.z);
            out.writeInt(op.tile);
            out.writeInt(op.data);
        }
        System.err.printf("  natural inconsistent: sky %d block %d%n", inconsistent(level, LightLayer.Sky, kx0, kz0, kx1, kz1), inconsistent(level, LightLayer.Block, kx0, kz0, kx1, kz1));
        byte[][] natural = snapshot(level);
        Map<Long, byte[][]> nat = new HashMap<>();
        for (int cx = kx0; cx <= kx1; cx++) {
            for (int cz = kz0; cz <= kz1; cz++) {
                LevelChunk c = level.source.chunks.get(key(cx, cz));
                nat.put(key(cx, cz), new byte[][]{c.skyLight.data.clone(), c.blockLight.data.clone()});
            }
        }
        int passes = settle(level, lx0, lz0, lx1, lz1);
        System.err.printf("  settled inconsistent: sky %d block %d%n", inconsistent(level, LightLayer.Sky, kx0, kz0, kx1, kz1), inconsistent(level, LightLayer.Block, kx0, kz0, kx1, kz1));
        int skyDiff = 0, blockDiff = 0;
        for (int cx = kx0; cx <= kx1; cx++) {
            for (int cz = kz0; cz <= kz1; cz++) {
                LevelChunk c = level.source.chunks.get(key(cx, cz));
                byte[][] n = nat.get(key(cx, cz));
                byte[][] prev = prevSettled.get(key(cx, cz));
                out.writeLong(fnv(c.blocks));
                out.write(c.heightmap);
                byte[][] settled = {c.skyLight.data, c.blockLight.data};
                for (int layer = 0; layer < 2; layer++) {
                    if (prev == null) {
                        out.writeByte(0);
                        out.write(settled[layer]);
                    } else {
                        out.writeByte(1);
                        writeDiff(out, prev[layer], settled[layer]);
                    }
                    writeDiff(out, settled[layer], n[layer]);
                }
                prevSettled.put(key(cx, cz), new byte[][]{settled[0].clone(), settled[1].clone()});
                skyDiff += diff(c.skyLight.data, n[0]);
                blockDiff += diff(c.blockLight.data, n[1]);
            }
        }
        restore(level, natural);
        System.err.printf("%s / %s: %d ops, settled in %d passes; natural differs from settled at %d sky and %d block values%n",
            scene, stage.name, stage.ops.size(), passes, skyDiff, blockDiff);
        return 1;
    }

    // ---- Main --------------------------------------------------------------------------------------------------

    /**
     * Gives every block its icons, as the client's texture atlas does at start. The lit furnace and the
     * jack-o'-lantern find their glowing face by comparing icons; without this every icon is null, every face
     * matches, and they glow from all six faces, which the game never does.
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

    /** An icon that is only itself: equal to nothing else, every other call answered with zero. */
    static Icon newIcon() {
        return (Icon) java.lang.reflect.Proxy.newProxyInstance(Icon.class.getClassLoader(), new Class<?>[]{Icon.class}, (proxy, method, args) -> {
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

    public static void main(String[] args) throws Exception {
        java.util.Locale.setDefault(java.util.Locale.ROOT);
        java.io.PrintStream stdout = System.out;
        System.setOut(new java.io.PrintStream(java.io.OutputStream.nullOutputStream()));
        Tile.tiles[1].getClass();
        Item.items[256].getClass();
        System.setOut(stdout);
        registerIcons();

        String mode = args.length > 0 ? args[0] : "data";
        switch (mode) {
            case "data" -> {
                File dir = new File(args.length > 1 ? args[1] : "crates/world/tests/data");
                for (Scene scene : SCENES) {
                    if (args.length > 2 && !args[2].equals(scene.name)) {
                        continue;
                    }
                    writeScene(scene, dir);
                }
            }
            case "dig" -> digData(args);
            case "bench" -> bench();
            case "gendiff" -> gendiff(args);
            default -> throw new IllegalArgumentException("mode: data, dig, bench or gendiff");
        }
    }


    /** LightUpdate's rule at one place: what b1.7.3 would set there from its neighbours. */
    static int rule(Level level, LightLayer layer, int x, int y, int z) {
        int tile = level.getTile(x, y, z);
        int block = Tile.lightBlock[tile];
        if (block == 0) {
            block = 1;
        }
        int emit = layer == LightLayer.Sky ? (level.isSkyLit(x, y, z) ? 15 : 0) : Tile.ownEmission(tile);
        if (block >= 15 && emit == 0) {
            return 0;
        }
        int[][] n = {{-1, 0, 0, 5}, {1, 0, 0, 4}, {0, -1, 0, 1}, {0, 1, 0, 0}, {0, 0, -1, 3}, {0, 0, 1, 2}};
        int target = 0;
        for (int[] d : n) {
            int nx = x + d[0], ny = y + d[1], nz = z + d[2];
            int light = level.getBrightness(layer, nx, ny, nz);
            if (layer == LightLayer.Block && light < 15) {
                int t = level.getTile(nx, ny, nz);
                if (Tile.facedLight[t]) {
                    light = Math.max(light, Tile.tiles[t].getGlow(level, nx, ny, nz, d[3]));
                }
            }
            target = Math.max(target, light);
        }
        target -= block;
        if (target < 0) {
            target = 0;
        }
        return Math.max(target, emit);
    }

    static int inconsistent(Level level, LightLayer layer, int cx0, int cz0, int cx1, int cz1) {
        int n = 0;
        for (int x = cx0 * 16; x < cx1 * 16 + 16; x++) {
            for (int z = cz0 * 16; z < cz1 * 16 + 16; z++) {
                for (int y = 0; y < 128; y++) {
                    if (level.getBrightness(layer, x, y, z) != rule(level, layer, x, y, z)) {
                        n++;
                    }
                }
            }
        }
        return n;
    }

    // ---- The big dig (RESEARCH.md section 2) ------------------------------------------------------------------

    /** Half the width of the dig: it is 2 * DIG_R + 1 = 49 blocks across. */
    static final int DIG_R = 24;

    static final int RUNS = 7;

    static void bench() {
        System.err.println("JIT warm-up: the same dig at (2000, 2000), twice");
        benchDig(2000, 2000, false);
        benchDig(2000, 2000, false);
        System.err.println("measured: the dig at (3000, 3000)");
        double[][] runs = new double[RUNS][];
        for (int i = 0; i < RUNS; i++) {
            runs[i] = benchDig(3000, 3000, i == 0);
        }
        System.err.printf("medians of %d digs: new chunks %.3f ms each; drain cavern %.2f ms, glowstone %.2f ms, opened %.2f ms, all three %.2f ms%n",
            RUNS, median(runs, 0), median(runs, 1), median(runs, 2), median(runs, 3), median(runs, 4));
    }

    static double median(double[][] runs, int k) {
        double[] v = new double[runs.length];
        for (int i = 0; i < runs.length; i++) {
            v[i] = runs[i][k];
        }
        java.util.Arrays.sort(v);
        return v[v.length / 2];
    }

    /**
     * The harness's dig scene on seed 4242, unpopulated terrain (pc-worldgen makes the same blocks): a 49 x 21 x 49
     * cavern dug from 40 to 20 blocks under the ground at (ox, oz), 100 glowstone set in its roof, then the 49 x 18 x 49
     * blocks from the roof to 2 under the ground opened. Every edit is setTileNoUpdate, which asks for b1.7.3's light
     * updates and nothing else. Each phase's edits are timed, then the drain of the light queue; crates/worldgen/
     * examples/light_bench.rs does the same in Rust.
     */
    static double[] benchDig(int ox, int oz, boolean print) {
        RefLevel level = newLevel(0, 4242L, false);
        int cx0 = (ox - DIG_R - 32) >> 4, cz0 = (oz - DIG_R - 32) >> 4;
        int cx1 = (ox + DIG_R + 32) >> 4, cz1 = (oz + DIG_R + 32) >> 4;
        long create = 0, light = 0;
        int made = 0;
        for (int cx = cx0; cx <= cx1; cx++) {
            for (int cz = cz0; cz <= cz1; cz++) {
                long t0 = System.nanoTime();
                level.source.create(cx, cz);
                long t1 = System.nanoTime();
                drain(level);
                create += t1 - t0;
                light += System.nanoTime() - t1;
                made++;
            }
        }
        int oy = level.getTopSolidBlock(ox, oz);
        int rx0 = (ox - DIG_R) >> 4, rz0 = (oz - DIG_R) >> 4, rx1 = (ox + DIG_R) >> 4, rz1 = (oz + DIG_R) >> 4;
        if (print) {
            System.err.printf("  %d chunks: making them %.3f ms each, then draining their light %.3f ms each%n", made,
                create / 1e6 / made, light / 1e6 / made);
            System.err.printf("  ground at y %d%n", oy);
        }
        double[] times = new double[5];
        times[0] = light / 1e6 / made;
        times[1] = phase(level, "cavern", print, rx0, rz0, rx1, rz1, () -> fillNoUpdate(level, ox - DIG_R, oy - 40, oz - DIG_R, ox + DIG_R, oy - 20, oz + DIG_R, 0)) / 1e6;
        times[2] = phase(level, "glowstone", print, rx0, rz0, rx1, rz1, () -> {
            for (int i = 0; i < 100; i++) {
                level.setTileNoUpdate(ox + (i * 7) % 49 - DIG_R, oy - 19, oz + (i * 31) % 49 - DIG_R, Tile.lightGem.id);
            }
        }) / 1e6;
        times[3] = phase(level, "opened", print, rx0, rz0, rx1, rz1, () -> fillNoUpdate(level, ox - DIG_R, oy - 19, oz - DIG_R, ox + DIG_R, oy - 2, oz + DIG_R, 0)) / 1e6;
        times[4] = times[1] + times[2] + times[3];
        return times;
    }

    /**
     * b1.7.3's light through the big dig at (3000, 3000), untimed, for crates/worldgen/tests/light_dig_b173.rs (WP24).
     * The same chunks are made and the same edits made as in benchDig, each followed by draining the queue. Written as
     * text, gzipped, to light_dig_b173.txt.gz, a line each:
     *   chunks cx0 cz0 cx1 cz1      the chunks made, inclusive
     *   ring rx0 rz0 rx1 rz1        the dug chunks and the ring round them, where places off the rule are listed
     *   ground y                    the ground at the dig's middle
     *   new cx cz pending calls     as each chunk is made, x-major: the boxes queued, and updateLights() calls to drain
     *   phase name pending calls    "made" once all are made (0 0), then cavern, glowstone and opened
     *   chunk cx cz height sky block   after each phase, each chunk's FNV-1a 64 hashes of its heightmap, sky light and
     *                               block light as b1.7.3 stores them, signed decimal, x-major
     *   off sky|block x y z light rule  after each phase, each place in the ring off LightUpdate's rule, x, z, then y
     */
    static void digData(String[] args) throws IOException {
        File dir = new File(args.length > 1 ? args[1] : "crates/worldgen/tests/data");
        int ox = 3000, oz = 3000;
        RefLevel level = newLevel(0, 4242L, false);
        StringBuilder s = new StringBuilder();
        int cx0 = (ox - DIG_R - 32) >> 4, cz0 = (oz - DIG_R - 32) >> 4;
        int cx1 = (ox + DIG_R + 32) >> 4, cz1 = (oz + DIG_R + 32) >> 4;
        int rx0 = ((ox - DIG_R) >> 4) - 1, rz0 = ((oz - DIG_R) >> 4) - 1, rx1 = ((ox + DIG_R) >> 4) + 1, rz1 = ((oz + DIG_R) >> 4) + 1;
        s.append(String.format("chunks %d %d %d %d\n", cx0, cz0, cx1, cz1));
        s.append(String.format("ring %d %d %d %d\n", rx0, rz0, rx1, rz1));
        for (int cx = cx0; cx <= cx1; cx++) {
            for (int cz = cz0; cz <= cz1; cz++) {
                level.source.create(cx, cz);
                int pending = level.getPendingLightUpdates();
                int calls = drainCounting(level);
                s.append(String.format("new %d %d %d %d\n", cx, cz, pending, calls));
            }
        }
        int oy = level.getTopSolidBlock(ox, oz);
        s.append(String.format("ground %d\n", oy));
        digPhase(level, s, "made", 0, 0, cx0, cz0, cx1, cz1, rx0, rz0, rx1, rz1);
        fillNoUpdate(level, ox - DIG_R, oy - 40, oz - DIG_R, ox + DIG_R, oy - 20, oz + DIG_R, 0);
        int pending = level.getPendingLightUpdates();
        digPhase(level, s, "cavern", pending, drainCounting(level), cx0, cz0, cx1, cz1, rx0, rz0, rx1, rz1);
        for (int i = 0; i < 100; i++) {
            level.setTileNoUpdate(ox + (i * 7) % 49 - DIG_R, oy - 19, oz + (i * 31) % 49 - DIG_R, Tile.lightGem.id);
        }
        pending = level.getPendingLightUpdates();
        digPhase(level, s, "glowstone", pending, drainCounting(level), cx0, cz0, cx1, cz1, rx0, rz0, rx1, rz1);
        fillNoUpdate(level, ox - DIG_R, oy - 19, oz - DIG_R, ox + DIG_R, oy - 2, oz + DIG_R, 0);
        pending = level.getPendingLightUpdates();
        digPhase(level, s, "opened", pending, drainCounting(level), cx0, cz0, cx1, cz1, rx0, rz0, rx1, rz1);
        writeGzip(new File(dir, "light_dig_b173.txt.gz"), s.toString().getBytes(java.nio.charset.StandardCharsets.US_ASCII));
    }

    static void digPhase(RefLevel level, StringBuilder s, String name, int pending, int calls, int cx0, int cz0, int cx1, int cz1, int rx0, int rz0, int rx1, int rz1) {
        s.append(String.format("phase %s %d %d\n", name, pending, calls));
        for (int cx = cx0; cx <= cx1; cx++) {
            for (int cz = cz0; cz <= cz1; cz++) {
                LevelChunk c = level.source.chunks.get(key(cx, cz));
                s.append(String.format("chunk %d %d %d %d %d\n", cx, cz, fnv(c.heightmap), fnv(c.skyLight.data), fnv(c.blockLight.data)));
            }
        }
        int sky = 0, block = 0;
        for (int x = rx0 * 16; x < rx1 * 16 + 16; x++) {
            for (int z = rz0 * 16; z < rz1 * 16 + 16; z++) {
                for (int y = 0; y < 128; y++) {
                    for (LightLayer layer : new LightLayer[]{LightLayer.Sky, LightLayer.Block}) {
                        int light = level.getBrightness(layer, x, y, z);
                        int rule = rule(level, layer, x, y, z);
                        if (light != rule) {
                            s.append(String.format("off %s %d %d %d %d %d\n", layer == LightLayer.Sky ? "sky" : "block", x, y, z, light, rule));
                            if (layer == LightLayer.Sky) {
                                sky++;
                            } else {
                                block++;
                            }
                        }
                    }
                }
            }
        }
        System.err.printf("%-9s %7d boxes queued, %4d calls; off the rule in the ring: sky %d, block %d%n", name, pending, calls, sky, block);
    }

    static void fillNoUpdate(Level level, int x0, int y0, int z0, int x1, int y1, int z1, int tile) {
        for (int x = x0; x <= x1; x++) {
            for (int z = z0; z <= z1; z++) {
                for (int y = y0; y <= y1; y++) {
                    level.setTileNoUpdate(x, y, z, tile);
                }
            }
        }
    }

    /** Times the edits, then the drain; answers the drain's nanoseconds. */
    static long phase(RefLevel level, String name, boolean print, int rx0, int rz0, int rx1, int rz1, Runnable edits) {
        long t0 = System.nanoTime();
        edits.run();
        long t1 = System.nanoTime();
        int pending = level.getPendingLightUpdates();
        drain(level);
        long t2 = System.nanoTime();
        if (!print) {
            return t2 - t1;
        }
        System.err.printf("  %-9s edits %8.2f ms, %7d boxes queued, drain %9.2f ms; then off the rule: sky %d, block %d%n", name,
            (t1 - t0) / 1e6, pending, (t2 - t1) / 1e6, inconsistent(level, LightLayer.Sky, rx0 - 1, rz0 - 1, rx1 + 1, rz1 + 1),
            inconsistent(level, LightLayer.Block, rx0 - 1, rz0 - 1, rx1 + 1, rz1 + 1));
        return t2 - t1;
    }

    // ---- What population reads ---------------------------------------------------------------------------------

    /**
     * Population reads light (lakes turn dirt to grass where the sky reaches, flowers and reeds want light 8 or the
     * sky, mushrooms less than 13, snow and ice less than 10 of block light). b1.7.3 reads its own light at that moment.
     * The Rust engine settles light everywhere b1.7.3 leaves it wrong, so a world made with it may differ. This makes a
     * square of chunks three times and counts the blocks that differ from b1.7.3's own:
     * - "joined": before each chunk is made, the light round it is settled (the Rust engine runs between chunks, and a
     *   new chunk is populated before the engine lights it: its light is recalcHeightmap's, as in b1.7.3);
     * - "lit": the light is settled again after the new chunk is in and before population (the engine runs, or a worker
     *   lit the chunk, before population).
     */
    static void gendiff(String[] args) {
        if (args.length > 3) {
            gendiffRegion(Long.parseLong(args[1]), Integer.parseInt(args[2]), Integer.parseInt(args[3]), 8);
            return;
        }
        gendiffRegion(42L, 0, 0, 8);
        gendiffRegion(4242L, 184, 184, 8);
    }

    static void gendiffRegion(long seed, int cx0, int cz0, int side) {
        Map<Long, byte[]> natural = makeRegion(seed, cx0, cz0, side, 0);
        for (int variant = 1; variant <= 2; variant++) {
            Map<Long, byte[]> other = makeRegion(seed, cx0, cz0, side, variant);
            Map<String, Integer> changes = new java.util.TreeMap<>();
            int differ = 0, chunks = 0;
            for (int cx = cx0; cx < cx0 + side - 1; cx++) {
                for (int cz = cz0; cz < cz0 + side - 1; cz++) {
                    byte[] a = natural.get(key(cx, cz)), b = other.get(key(cx, cz));
                    boolean any = false;
                    for (int i = 0; i < a.length; i++) {
                        if (a[i] != b[i]) {
                            differ++;
                            any = true;
                            changes.merge((a[i] & 255) + " -> " + (b[i] & 255), 1, Integer::sum);
                            if (differ <= 12) {
                                System.err.printf("    (%d, %d, %d): %d -> %d%n", cx * 16 + (i >> 11), i & 127, cz * 16 + (i >> 7 & 15), a[i] & 255, b[i] & 255);
                            }
                        }
                    }
                    chunks += any ? 1 : 0;
                }
            }
            System.err.printf("seed %d, chunks (%d, %d) + %d, %s: %d blocks differ from b1.7.3's world, in %d of %d populated chunks %s%n",
                seed, cx0, cz0, side, variant == 1 ? "joined" : "lit", differ, chunks, (side - 1) * (side - 1), changes);
        }
    }

    /** Makes and populates a square of chunks, x-major, draining the light after each; answers their blocks. */
    static Map<Long, byte[]> makeRegion(long seed, int cx0, int cz0, int side, int variant) {
        long t = System.nanoTime();
        RefLevel level = newLevel(0, seed, true);
        if (variant == 2) {
            level.source.beforePopulate = (x, z) -> settle(level, x - 3, z - 3, x + 3, z + 3);
        }
        for (int cx = cx0; cx < cx0 + side; cx++) {
            for (int cz = cz0; cz < cz0 + side; cz++) {
                if (variant == 1) {
                    settle(level, cx - 3, cz - 3, cx + 3, cz + 3);
                }
                level.source.create(cx, cz);
                drain(level);
            }
        }
        Map<Long, byte[]> blocks = new HashMap<>();
        for (int cx = cx0; cx < cx0 + side; cx++) {
            for (int cz = cz0; cz < cz0 + side; cz++) {
                blocks.put(key(cx, cz), level.source.chunks.get(key(cx, cz)).blocks.clone());
            }
        }
        System.err.printf("  (variant %d made in %.1f s)%n", variant, (System.nanoTime() - t) / 1e9);
        return blocks;
    }
}
