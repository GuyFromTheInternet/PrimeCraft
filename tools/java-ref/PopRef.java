import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.lang.reflect.Field;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.zip.GZIPOutputStream;
import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.biome.Biome;
import net.minecraft.world.level.chunk.ChunkSource;
import net.minecraft.world.level.chunk.EmptyLevelChunk;
import net.minecraft.world.level.chunk.LevelChunk;
import net.minecraft.world.level.dimension.Dimension;
import net.minecraft.world.level.dimension.FlatDimension;
import net.minecraft.world.level.levelgen.RandomLevelSource;
import net.minecraft.world.level.levelgen.feature.BasicTree;
import net.minecraft.world.level.levelgen.feature.BirchFeature;
import net.minecraft.world.level.levelgen.feature.CactusFeature;
import net.minecraft.world.level.levelgen.feature.ClayFeature;
import net.minecraft.world.level.levelgen.feature.DeadBushFeature;
import net.minecraft.world.level.levelgen.feature.Feature;
import net.minecraft.world.level.levelgen.feature.FlowerFeature;
import net.minecraft.world.level.levelgen.feature.HellFireFeature;
import net.minecraft.world.level.levelgen.feature.HellPortalFeature;
import net.minecraft.world.level.levelgen.feature.HellSpringFeature;
import net.minecraft.world.level.levelgen.feature.LakeFeature;
import net.minecraft.world.level.levelgen.feature.LightGemFeature;
import net.minecraft.world.level.levelgen.feature.MonsterRoomFeature;
import net.minecraft.world.level.levelgen.feature.OreFeature;
import net.minecraft.world.level.levelgen.feature.PineFeature;
import net.minecraft.world.level.levelgen.feature.PumpkinFeature;
import net.minecraft.world.level.levelgen.feature.ReedsFeature;
import net.minecraft.world.level.levelgen.feature.SpringFeature;
import net.minecraft.world.level.levelgen.feature.SpruceFeature;
import net.minecraft.world.level.levelgen.feature.TallgrassFeature;
import net.minecraft.world.level.levelgen.feature.TreeFeature;
import net.minecraft.world.level.levelgen.structure.KonsentBuilding;
import net.minecraft.world.level.levelgen.structure.KonsentSites;
import net.minecraft.world.level.storage.MemoryLevelStorage;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.level.tile.entity.ChestTileEntity;
import net.minecraft.world.level.tile.entity.MobSpawnerTileEntity;
import net.minecraft.world.level.tile.entity.TileEntity;

/**
 * Population reference data for WP09 (population, features and the Konsent) from the Java game's classes, for
 * crates/worldgen/tests/population_parity.rs, and the Java side of the population speed measurement.
 *
 *   JAVA="C:/Program Files/Java/jdk-25/bin/java.exe"
 *   CP=D:/Downoloads/MinecraftMod/minecraft/bin
 *   "$JAVA" -cp $CP tools/java-ref/PopRef.java data crates/worldgen/tests/data
 *   "$JAVA" -cp $CP tools/java-ref/PopRef.java find <seed>
 *   "$JAVA" -Xmx1g -cp $CP tools/java-ref/PopRef.java bench
 *   "$JAVA" -cp $CP tools/java-ref/PopRef.java dump <scene> <dir>
 *
 * "data" writes population.bin.gz (through a .new file renamed at the end). "find" lists, for a seed, the biome of
 * chunks near the origin and the Konsent sites of the regions round it, to choose scenes. "bench" times population.
 * "dump" writes one population scene's chunks whole (blocks and data), for finding where a difference lies.
 *
 * A level here is the dimension's real level on a chunk source of our own (GenSource) that wraps the dimension's
 * real level source and makes, lights and populates chunks as ServerChunkCache.create does, without storage. With
 * cascade on, reading a chunk that is not there makes it, as the single-player ServerChunkCache.getChunk did; with
 * cascade off, it reads as EmptyLevelChunk, as LightRef's source and the dedicated server did. The level's random is
 * a TrackedRandom seeded with the level seed, and so is the level source's (swapped in after it is made: every use
 * reseeds it first, or follows a getChunk that did), so that their state can be written out.
 *
 * The file (big-endian, as DataOutputStream writes), "PCPOP001", then sections, each a byte tag:
 *   1 population scene: UTF name, int dimension (0 overworld, -1 Nether, 1 sky, 2 flat), long seed, byte cascade,
 *     int skyDarken, int made cx0 cz0 cx1 cz1 (made x-major, the light drained after each), int compared cx0 cz0 cx1
 *     cz1, then int count and (int x, int z) of every chunk made, in order (cascades included), then for each
 *     compared chunk x-major: the chunk's state (below), then long: the next nextLong() of the level's random and of
 *     the source's random.
 *   2 feature: UTF name, int dimension, long seed, int made cx0 cz0 cx1 cz1 (unpopulated, x-major, drained after
 *     each), long random seed, int tries, each: int x y z, byte placed, long the random's next nextLong(); then for
 *     each made chunk x-major its state, then the level random's next nextLong().
 *   3 sites: long seed, int rx0 rz0 rx1 rz1, for each region x-major: byte has, and if it has: int x y z rotation,
 *     long seed, int bounds x0 z0 x1 z1; then int count of nearest queries, each int x z regions, byte found and if
 *     found int x z of the site's origin.
 *   4 building: UTF name, int x y z rotation, long seed, byte whole (1: one build over the bounds; 0: one build per
 *     chunk, in the order written), int made cx0 cz0 cx1 cz1 (flat, unpopulated), int builds, each int x0 z0 x1 z1;
 *     then for each made chunk x-major its state.
 *   5 sapling: UTF name, long seed, int made cx0 cz0 cx1 cz1 (flat), int tries, each int kind (0 TreeFeature, 1
 *     BasicTree, 2 Birch, 3 Pine, 4 Spruce) x y z, byte placed, long the level random's next nextLong(); then for
 *     each made chunk x-major its state.
 *   0 end.
 * A chunk's state: long FNV-1a 64 hashes of its blocks[32768], data[16384], heightmap[256], skyLight[16384] and
 * blockLight[16384] (b1.7.3 layouts), byte terrainPopulated, then int count of block entities and, sorted by x, y,
 * z: int x y z, UTF id, then for "MobSpawner" UTF entityId, for "Chest" int count and for each item byte slot, int
 * id count aux.
 *
 * Keep this file ASCII.
 */
public class PopRef {
    static long key(int x, int z) {
        return ((long) x << 32) ^ (z & 0xFFFFFFFFL);
    }

    /** java.util.Random with its state where it can be read: the same LCG through next(bits). */
    static class TrackedRandom extends Random {
        long s;

        TrackedRandom(long seed) {
            super(seed);
        }

        public synchronized void setSeed(long seed) {
            this.s = (seed ^ 0x5DEECE66DL) & ((1L << 48) - 1);
            super.setSeed(seed);
        }

        protected int next(int bits) {
            this.s = (this.s * 0x5DEECE66DL + 0xBL) & ((1L << 48) - 1);
            return (int) (this.s >>> (48 - bits));
        }

        /** The next nextLong() this random would give, leaving it as it is. */
        long peekLong() {
            long saved = this.s;
            long v = this.nextLong();
            this.s = saved;
            return v;
        }
    }

    // ---- A level on a chunk source of our own ------------------------------------------------------------------

    static class GenSource implements ChunkSource {
        Level level;
        ChunkSource levelSource;
        boolean populate = true;
        boolean cascade = false;
        final Map<Long, LevelChunk> chunks = new HashMap<>();
        final List<int[]> made = new ArrayList<>();
        LevelChunk empty;

        public boolean hasChunk(int x, int z) {
            return this.chunks.containsKey(key(x, z));
        }

        public LevelChunk getChunk(int x, int z) {
            LevelChunk c = this.chunks.get(key(x, z));
            if (c != null) {
                return c;
            }
            if (this.cascade) {
                return this.create(x, z);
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
            this.made.add(new int[]{x, z});
            c.lightLava();
            c.relightFacedLights();
            c.load();
            if (!this.populate) {
                c.terrainPopulated = true;
                return c;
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
            return "PopRef";
        }
    }

    static GenSource nextSource;

    static class RefLevel extends Level {
        GenSource source;
        TrackedRandom sourceRandom;

        RefLevel(Dimension dimension, long seed) {
            super(new MemoryLevelStorage(), "ref", dimension, seed);
            // b1.7.3 seeds the level random from the clock, and population's springs flow with it (instaTick). A
            // fixed seed makes every run the same.
            this.random = new TrackedRandom(seed);
        }

        protected ChunkSource createChunkSource() {
            this.source = nextSource;
            this.source.level = this;
            this.source.levelSource = this.dimension.createRandomLevelSource();
            this.sourceRandom = swapRandom(this.source.levelSource);
            return this.source;
        }
    }

    /** Puts a TrackedRandom in place of a level source's own random, if it has one. */
    static TrackedRandom swapRandom(ChunkSource levelSource) {
        for (Class<?> c = levelSource.getClass(); c != null; c = c.getSuperclass()) {
            try {
                Field f = c.getDeclaredField("random");
                f.setAccessible(true);
                TrackedRandom r = new TrackedRandom(0);
                f.set(levelSource, r);
                return r;
            } catch (NoSuchFieldException e) {
                // not this class
            } catch (IllegalAccessException e) {
                throw new RuntimeException(e);
            }
        }
        return null;
    }

    /** Dimension codes: 0 overworld, -1 Nether, 1 sky, 2 flat. */
    static Dimension dimension(int code) {
        return code == 2 ? new FlatDimension() : Dimension.getNew(code);
    }

    static RefLevel newLevel(int dimension, long seed, boolean populate, boolean cascade) {
        nextSource = new GenSource();
        nextSource.populate = populate;
        nextSource.cascade = cascade;
        return new RefLevel(dimension(dimension), seed);
    }

    static void drain(Level level) {
        while (level.updateLights()) {
        }
    }

    static void generate(RefLevel level, int cx0, int cz0, int cx1, int cz1) {
        for (int cx = cx0; cx <= cx1; cx++) {
            for (int cz = cz0; cz <= cz1; cz++) {
                level.source.create(cx, cz);
                drain(level);
            }
        }
    }

    // ---- Writing a chunk ---------------------------------------------------------------------------------------

    static long fnv(byte[] bytes) {
        long h = 0xcbf29ce484222325L;
        for (byte b : bytes) {
            h ^= b & 0xFF;
            h *= 0x100000001b3L;
        }
        return h;
    }

    static String tileEntityId(TileEntity te) {
        if (te instanceof ChestTileEntity) {
            return "Chest";
        }
        if (te instanceof MobSpawnerTileEntity) {
            return "MobSpawner";
        }
        return te.getClass().getSimpleName();
    }

    static void writeChunk(DataOutputStream out, LevelChunk c) throws IOException {
        out.writeLong(fnv(c.blocks));
        out.writeLong(fnv(c.data.data));
        out.writeLong(fnv(c.heightmap));
        out.writeLong(fnv(c.skyLight.data));
        out.writeLong(fnv(c.blockLight.data));
        out.writeByte(c.terrainPopulated ? 1 : 0);
        List<TileEntity> list = new ArrayList<>(c.tileEntities.values());
        list.sort(Comparator.<TileEntity>comparingInt(t -> t.x).thenComparingInt(t -> t.y).thenComparingInt(t -> t.z));
        out.writeInt(list.size());
        for (TileEntity te : list) {
            out.writeInt(te.x);
            out.writeInt(te.y);
            out.writeInt(te.z);
            String id = tileEntityId(te);
            out.writeUTF(id);
            if (te instanceof MobSpawnerTileEntity spawner) {
                out.writeUTF(spawner.getEntityId());
            } else if (te instanceof ChestTileEntity chest) {
                int n = 0;
                for (int i = 0; i < chest.getContainerSize(); i++) {
                    if (chest.getItem(i) != null) {
                        n++;
                    }
                }
                out.writeInt(n);
                for (int i = 0; i < chest.getContainerSize(); i++) {
                    ItemInstance item = chest.getItem(i);
                    if (item != null) {
                        out.writeByte(i);
                        out.writeInt(item.id);
                        out.writeInt(item.count);
                        out.writeInt(item.getAuxValue());
                    }
                }
            }
        }
    }

    static void writeChunks(DataOutputStream out, RefLevel level, int cx0, int cz0, int cx1, int cz1) throws IOException {
        for (int cx = cx0; cx <= cx1; cx++) {
            for (int cz = cz0; cz <= cz1; cz++) {
                writeChunk(out, level.source.chunks.get(key(cx, cz)));
            }
        }
    }

    // ---- Population scenes -------------------------------------------------------------------------------------

    record Scene(String name, int dimension, long seed, boolean cascade, int cx0, int cz0, int cx1, int cz1) {
    }

    static final Scene[] SCENES = {
        // Rainforest, forest and seasonal forest: big trees (BasicTree), birches, the most trees a chunk.
        new Scene("forest_42", 0, 42L, true, -21, -5, -15, 1),
        // Desert: cactus, dead bushes, reeds by water, no trees.
        new Scene("desert_42", 0, 42L, true, -40, -30, -35, -25),
        // Taiga, tundra and swamp: pines and spruces, snow and ice.
        new Scene("taiga_tundra", 0, -7046273432161085532L, true, -40, -40, -34, -34),
        // Swampland and savanna on another seed.
        new Scene("swamp_12345", 0, 12345L, true, 32, 24, 37, 29),
        new Scene("nether_42", -1, 42L, true, -3, -3, 2, 2),
        new Scene("sky_42", 1, 42L, true, -3, -3, 2, 2),
        new Scene("flat", 2, 42L, true, 0, 0, 2, 2),
        // A Konsent site (region -1,-1: chunks -14,-9 to -8,-6), made as the single-player game made it (a read of a
        // missing chunk makes it) and as the dedicated server did (it reads air).
        new Scene("konsent_create", 0, -7046273432161085532L, true, -15, -10, -7, -5),
        new Scene("konsent_air", 0, -7046273432161085532L, false, -15, -10, -7, -5),
    };

    static Scene scene(String name) {
        for (Scene s : SCENES) {
            if (s.name.equals(name)) {
                return s;
            }
        }
        throw new IllegalArgumentException("no scene " + name);
    }

    static RefLevel runScene(Scene s) {
        RefLevel level = newLevel(s.dimension, s.seed, true, false);
        level.source.cascade = s.cascade;
        generate(level, s.cx0, s.cz0, s.cx1, s.cz1);
        return level;
    }

    static void writeScene(DataOutputStream out, Scene s) throws IOException {
        RefLevel level = runScene(s);
        out.writeByte(1);
        out.writeUTF(s.name);
        out.writeInt(s.dimension);
        out.writeLong(s.seed);
        out.writeByte(s.cascade ? 1 : 0);
        out.writeInt(level.skyDarken);
        for (int v : new int[]{s.cx0, s.cz0, s.cx1, s.cz1}) {
            out.writeInt(v);
        }
        out.writeInt(level.source.made.size());
        for (int[] m : level.source.made) {
            out.writeInt(m[0]);
            out.writeInt(m[1]);
            writeChunk(out, level.source.chunks.get(key(m[0], m[1])));
        }
        out.writeLong(((TrackedRandom) level.random).peekLong());
        out.writeByte(level.sourceRandom == null ? 0 : 1);
        out.writeLong(level.sourceRandom == null ? 0 : level.sourceRandom.peekLong());
        int populated = 0;
        for (LevelChunk c : level.source.chunks.values()) {
            populated += c.terrainPopulated ? 1 : 0;
        }
        System.err.println("scene " + s.name + ": " + level.source.made.size() + " chunks made, " + populated + " populated;" + census(level));
    }

    /** How many of some placed blocks the scene's chunks hold, to see that a scene has what it is for. */
    static String census(RefLevel level) {
        int[] ids = {17, 18, 81, 83, 78, 79, 52, 54, 32, 86, 37, 38, 39, 40, 31, 82, 89, 51, 35, 4, 48};
        String[] names = {"log", "leaves", "cactus", "reeds", "snow", "ice", "spawner", "chest", "deadbush", "pumpkin",
            "flower", "rose", "mushroom1", "mushroom2", "tallgrass", "clay", "glowstone", "fire", "wool", "cobble", "mossy"};
        int[] counts = new int[256];
        for (LevelChunk c : level.source.chunks.values()) {
            for (byte b : c.blocks) {
                counts[b & 0xFF]++;
            }
        }
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < ids.length; i++) {
            if (counts[ids[i]] > 0) {
                sb.append(' ').append(names[i]).append(' ').append(counts[ids[i]]);
            }
        }
        return sb.toString();
    }

    // ---- Features alone ----------------------------------------------------------------------------------------

    /**
     * Where a try goes: SURFACE, the column's heightmap; RANGE, y uniform in lo..hi - 1; GROUND, the heightmap of a
     * column whose top block is grass or dirt; WATER, the top water block of a column that has one at lo..hi - 1;
     * FLOOR, an air block in lo..hi - 1 over a solid one; CEILING, an air block in lo..hi - 1 under netherrack. A
     * column that has no such spot is passed over for another (at most 200 times).
     */
    enum Spot {
        SURFACE, RANGE, GROUND, WATER, FLOOR, CEILING
    }

    record FeatureCase(String name, int dimension, long seed, int cx0, int cz0, java.util.function.Supplier<Feature> make,
        Spot spot, int lo, int hi, int tries) {
    }

    static FeatureCase surface(String name, int dimension, long seed, int cx0, int cz0, java.util.function.Supplier<Feature> make, int tries) {
        return new FeatureCase(name, dimension, seed, cx0, cz0, make, Spot.SURFACE, 0, 0, tries);
    }

    static FeatureCase ground(String name, int dimension, long seed, int cx0, int cz0, java.util.function.Supplier<Feature> make, int tries) {
        return new FeatureCase(name, dimension, seed, cx0, cz0, make, Spot.GROUND, 0, 0, tries);
    }

    static FeatureCase range(String name, int dimension, long seed, int cx0, int cz0, java.util.function.Supplier<Feature> make, int lo, int hi, int tries) {
        return new FeatureCase(name, dimension, seed, cx0, cz0, make, Spot.RANGE, lo, hi, tries);
    }

    static FeatureCase spot(Spot spot, String name, int dimension, long seed, int cx0, int cz0, java.util.function.Supplier<Feature> make, int lo, int hi, int tries) {
        return new FeatureCase(name, dimension, seed, cx0, cz0, make, spot, lo, hi, tries);
    }

    /** A spot for a try, as {x, y, z}. */
    static int[] chooseSpot(Level level, FeatureCase f, Random spots) {
        int[] spot = null;
        for (int attempt = 0; attempt < 200; attempt++) {
            int x = f.cx0 * 16 + 16 + spots.nextInt(48);
            int z = f.cz0 * 16 + 16 + spots.nextInt(48);
            int top = level.getHeightmap(x, z);
            List<Integer> ys = new ArrayList<>();
            switch (f.spot) {
                case SURFACE -> ys.add(top);
                case RANGE -> ys.add(f.lo + spots.nextInt(f.hi - f.lo));
                case GROUND -> {
                    int below = level.getTile(x, top - 1, z);
                    if (below == Tile.grass.id || below == Tile.dirt.id) {
                        ys.add(top);
                    }
                }
                case WATER -> {
                    for (int y = f.hi - 1; y >= f.lo; y--) {
                        if (level.getTile(x, y, z) == Tile.calmWater.id || level.getTile(x, y, z) == Tile.water.id) {
                            ys.add(y);
                            break;
                        }
                    }
                }
                case FLOOR -> {
                    for (int y = f.lo; y < f.hi; y++) {
                        if (level.getTile(x, y, z) == 0 && level.getMaterial(x, y - 1, z).isSolid()) {
                            ys.add(y);
                        }
                    }
                }
                case CEILING -> {
                    for (int y = f.lo; y < f.hi; y++) {
                        if (level.getTile(x, y, z) == 0 && level.getTile(x, y + 1, z) == Tile.hellRock.id) {
                            ys.add(y);
                        }
                    }
                }
            }
            if (!ys.isEmpty()) {
                return new int[]{x, ys.get(spots.nextInt(ys.size())), z};
            }
            spot = new int[]{x, top, z};
        }
        return spot;
    }

    /**
     * Each feature on unpopulated terrain, 5 x 5 chunks made from (cx0, cz0), at spots in the middle 3 x 3. The name
     * says which feature with which arguments; the Rust test reads it. BasicTree is given init(1, 1, 1), as population
     * gives it.
     */
    static FeatureCase[] features() {
        long w = 42L;
        long t = -7046273432161085532L;
        return new FeatureCase[]{
            ground("tree", 0, w, -21, -5, TreeFeature::new, 16),
            ground("basic_tree", 0, w, -21, -5, () -> {
                Feature f = new BasicTree();
                f.init(1.0, 1.0, 1.0);
                return f;
            }, 16),
            ground("birch", 0, w, -21, -5, BirchFeature::new, 16),
            ground("pine", 0, t, -40, -40, PineFeature::new, 16),
            ground("spruce", 0, t, -40, -40, SpruceFeature::new, 16),
            surface("flower:" + Tile.flower.id, 0, w, -21, -5, () -> new FlowerFeature(Tile.flower.id), 10),
            surface("flower:" + Tile.mushroom1.id, 0, w, -21, -5, () -> new FlowerFeature(Tile.mushroom1.id), 10),
            surface("tallgrass:" + Tile.tallgrass.id + ":1", 0, w, -21, -5, () -> new TallgrassFeature(Tile.tallgrass.id, 1), 10),
            surface("tallgrass:" + Tile.tallgrass.id + ":2", 0, t, -40, -40, () -> new TallgrassFeature(Tile.tallgrass.id, 2), 10),
            surface("dead_bush:" + Tile.deadBush.id, 0, w, -40, -30, () -> new DeadBushFeature(Tile.deadBush.id), 10),
            surface("reeds", 0, w, -40, -30, ReedsFeature::new, 20),
            surface("reeds", 0, t, -40, -40, ReedsFeature::new, 20),
            surface("cactus", 0, w, -40, -30, CactusFeature::new, 10),
            ground("pumpkin", 0, w, -21, -5, PumpkinFeature::new, 20),
            range("ore:" + Tile.dirt.id + ":32", 0, w, -21, -5, () -> new OreFeature(Tile.dirt.id, 32), 0, 128, 20),
            range("ore:" + Tile.coalOre.id + ":16", 0, w, -21, -5, () -> new OreFeature(Tile.coalOre.id, 16), 0, 128, 20),
            range("ore:" + Tile.ironOre.id + ":8", 0, w, -21, -5, () -> new OreFeature(Tile.ironOre.id, 8), 0, 64, 20),
            range("ore:" + Tile.lapisOre.id + ":6", 0, w, -21, -5, () -> new OreFeature(Tile.lapisOre.id, 6), 0, 32, 20),
            spot(Spot.WATER, "clay:32", 0, t, -40, -40, () -> new ClayFeature(32), 40, 64, 20),
            ground("lake:" + Tile.calmWater.id, 0, w, -21, -5, () -> new LakeFeature(Tile.calmWater.id), 6),
            range("lake:" + Tile.calmLava.id, 0, w, -21, -5, () -> new LakeFeature(Tile.calmLava.id), 8, 64, 6),
            range("spring:" + Tile.water.id, 0, w, -21, -5, () -> new SpringFeature(Tile.water.id), 8, 120, 60),
            range("spring:" + Tile.lava.id, 0, w, -21, -5, () -> new SpringFeature(Tile.lava.id), 8, 64, 60),
            spot(Spot.FLOOR, "monster_room", 0, w, -21, -5, MonsterRoomFeature::new, 5, 60, 300),
            range("hell_spring:" + Tile.lava.id, -1, w, -2, -2, () -> new HellSpringFeature(Tile.lava.id), 8, 120, 40),
            range("hell_fire", -1, w, -2, -2, HellFireFeature::new, 4, 124, 20),
            spot(Spot.CEILING, "light_gem", -1, w, -2, -2, LightGemFeature::new, 4, 124, 12),
            spot(Spot.CEILING, "hell_portal", -1, w, -2, -2, HellPortalFeature::new, 4, 124, 12),
            range("flower:" + Tile.mushroom2.id, -1, w, -2, -2, () -> new FlowerFeature(Tile.mushroom2.id), 4, 124, 20),
        };
    }

    static void writeFeature(DataOutputStream out, FeatureCase f, int index) throws IOException {
        RefLevel level = newLevel(f.dimension, f.seed, false, false);
        int cx1 = f.cx0 + 4;
        int cz1 = f.cz0 + 4;
        generate(level, f.cx0, f.cz0, cx1, cz1);
        long randomSeed = 1000L + index;
        TrackedRandom random = new TrackedRandom(randomSeed);
        Random spots = new Random(index * 7919L);
        out.writeByte(2);
        out.writeUTF(f.name);
        out.writeInt(f.dimension);
        out.writeLong(f.seed);
        for (int v : new int[]{f.cx0, f.cz0, cx1, cz1}) {
            out.writeInt(v);
        }
        out.writeLong(randomSeed);
        out.writeInt(f.tries);
        int placed = 0;
        for (int i = 0; i < f.tries; i++) {
            int[] spot = chooseSpot(level, f, spots);
            int x = spot[0];
            int y = spot[1];
            int z = spot[2];
            boolean ok = f.make.get().place(level, random, x, y, z);
            drain(level);
            placed += ok ? 1 : 0;
            out.writeInt(x);
            out.writeInt(y);
            out.writeInt(z);
            out.writeByte(ok ? 1 : 0);
            out.writeLong(random.peekLong());
        }
        writeChunks(out, level, f.cx0, f.cz0, cx1, cz1);
        out.writeLong(((TrackedRandom) level.random).peekLong());
        System.err.println("feature " + f.name + ": " + placed + " of " + f.tries + " placed");
    }

    // ---- The Konsent -------------------------------------------------------------------------------------------

    static Field field(Class<?> c, String name) throws NoSuchFieldException {
        Field f = c.getDeclaredField(name);
        f.setAccessible(true);
        return f;
    }

    static void writeSites(DataOutputStream out, long seed, int rx0, int rz0, int rx1, int rz1, int[][] queries) throws Exception {
        RefLevel level = newLevel(0, seed, false, false);
        KonsentSites sites = new KonsentSites(level, (RandomLevelSource) level.source.levelSource);
        Field seedField = field(KonsentBuilding.class, "seed");
        out.writeByte(3);
        out.writeLong(seed);
        for (int v : new int[]{rx0, rz0, rx1, rz1}) {
            out.writeInt(v);
        }
        int found = 0;
        for (int rx = rx0; rx <= rx1; rx++) {
            for (int rz = rz0; rz <= rz1; rz++) {
                KonsentBuilding b = sites.site(rx, rz);
                out.writeByte(b == null ? 0 : 1);
                if (b != null) {
                    found++;
                    out.writeInt(b.worldX(0, 0));
                    out.writeInt(b.baseY());
                    out.writeInt(b.worldZ(0, 0));
                    out.writeInt(b.rotation());
                    out.writeLong(seedField.getLong(b));
                    for (int v : b.bounds()) {
                        out.writeInt(v);
                    }
                }
            }
        }
        out.writeInt(queries.length);
        for (int[] q : queries) {
            KonsentBuilding b = sites.nearest(q[0], q[1], q[2]);
            out.writeInt(q[0]);
            out.writeInt(q[1]);
            out.writeInt(q[2]);
            out.writeByte(b == null ? 0 : 1);
            if (b != null) {
                out.writeInt(b.worldX(0, 0));
                out.writeInt(b.worldZ(0, 0));
            }
        }
        System.err.println("sites of " + seed + ": " + found + " of " + (rx1 - rx0 + 1) * (rz1 - rz0 + 1) + " regions");
    }

    /** A building on flat ground, built over its whole box at once or one population box (chunk + 8) at a time. */
    static void writeBuilding(DataOutputStream out, String name, int x, int y, int z, int rotation, long seed, boolean whole) throws IOException {
        RefLevel level = newLevel(2, 42L, false, false);
        int[] b = KonsentBuilding.bounds(x, z, rotation);
        int cx0 = (b[0] >> 4) - 1;
        int cz0 = (b[1] >> 4) - 1;
        int cx1 = (b[2] >> 4) + 1;
        int cz1 = (b[3] >> 4) + 1;
        generate(level, cx0, cz0, cx1, cz1);
        KonsentBuilding building = new KonsentBuilding(level, x, y, z, rotation, seed);
        List<int[]> builds = new ArrayList<>();
        if (whole) {
            builds.add(b);
        } else {
            for (int cx = cx0; cx < cx1; cx++) {
                for (int cz = cz0; cz < cz1; cz++) {
                    int xo = cx * 16;
                    int zo = cz * 16;
                    if (xo + 23 >= b[0] && xo + 8 <= b[2] && zo + 23 >= b[1] && zo + 8 <= b[3]) {
                        builds.add(new int[]{xo + 8, zo + 8, xo + 23, zo + 23});
                    }
                }
            }
        }
        out.writeByte(4);
        out.writeUTF(name);
        for (int v : new int[]{x, y, z, rotation}) {
            out.writeInt(v);
        }
        out.writeLong(seed);
        for (int v : new int[]{cx0, cz0, cx1, cz1}) {
            out.writeInt(v);
        }
        out.writeInt(builds.size());
        for (int[] box : builds) {
            for (int v : box) {
                out.writeInt(v);
            }
            building.build(box[0], box[1], box[2], box[3]);
            drain(level);
        }
        writeChunks(out, level, cx0, cz0, cx1, cz1);
        System.err.println("building " + name + ": " + builds.size() + " builds over " + (cx1 - cx0 + 1) * (cz1 - cz0 + 1) + " chunks");
    }

    // ---- Saplings ----------------------------------------------------------------------------------------------

    /**
     * Trees on flat grass with the level's random, as a sapling grows them: kinds 0 TreeFeature, 1 BasicTree (no
     * init, as the sapling has it), 2 Birch, 3 Pine, 4 Spruce; and kind 10 + data, a sapling of that data put there
     * and grown by Sapling.growTree.
     */
    static void writeSapling(DataOutputStream out) throws IOException {
        long seed = 42L;
        RefLevel level = newLevel(2, seed, false, false);
        int cx0 = 0;
        int cz0 = 0;
        int cx1 = 5;
        int cz1 = 5;
        generate(level, cx0, cz0, cx1, cz1);
        int[] kinds = {0, 1, 2, 3, 4, 0, 1, 2, 3, 4, 1, 1, 1, 10, 11, 12, 10, 11, 12, 10, 10, 10, 10, 10, 10};
        out.writeByte(5);
        out.writeUTF("flat");
        out.writeLong(seed);
        for (int v : new int[]{cx0, cz0, cx1, cz1}) {
            out.writeInt(v);
        }
        out.writeInt(kinds.length);
        for (int i = 0; i < kinds.length; i++) {
            int kind = kinds[i];
            int x = 16 + (i % 5) * 16;
            int z = 16 + (i / 5) * 16;
            int y = 64;
            boolean placed;
            if (kind >= 10) {
                level.setTileAndData(x, y, z, Tile.sapling.id, kind - 10);
                ((net.minecraft.world.level.tile.Sapling) Tile.sapling).growTree(level, x, y, z, level.random);
                placed = level.getTile(x, y, z) != Tile.sapling.id;
            } else {
                Feature f = switch (kind) {
                    case 0 -> new TreeFeature();
                    case 1 -> new BasicTree();
                    case 2 -> new BirchFeature();
                    case 3 -> new PineFeature();
                    default -> new SpruceFeature();
                };
                placed = f.place(level, level.random, x, y, z);
            }
            drain(level);
            out.writeInt(kind);
            out.writeInt(x);
            out.writeInt(y);
            out.writeInt(z);
            out.writeByte(placed ? 1 : 0);
            out.writeLong(((TrackedRandom) level.random).peekLong());
        }
        writeChunks(out, level, cx0, cz0, cx1, cz1);
        System.err.println("sapling: " + kinds.length + " trees");
    }

    // ---- All of it ---------------------------------------------------------------------------------------------

    static void data(File dir) throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        DataOutputStream out = new DataOutputStream(bytes);
        out.writeBytes("PCPOP001");
        for (Scene s : SCENES) {
            writeScene(out, s);
        }
        FeatureCase[] features = features();
        for (int i = 0; i < features.length; i++) {
            writeFeature(out, features[i], i);
        }
        long t = -7046273432161085532L;
        writeSites(out, t, -4, -4, 3, 3, new int[][]{{0, 0, 2}, {-180, -110, 1}, {5000, -3000, 3}, {-1000, 1000, 0}});
        writeSites(out, 42L, -4, -4, 3, 3, new int[][]{{0, 0, 2}, {100, -150, 0}, {-2000, 2000, 3}});
        writeSites(out, 12345L, -4, -4, 3, 3, new int[][]{{0, 0, 3}, {-1300, -150, 1}});
        writeBuilding(out, "rot0_whole", 8, 64, 8, 0, 0x1234_5678_9ABCL, true);
        writeBuilding(out, "rot0_chunks", 8, 64, 8, 0, 0x1234_5678_9ABCL, false);
        writeBuilding(out, "rot3_chunks", -40, 64, 300, 3, -77L, false);
        writeBuilding(out, "rot1_chunks", 100, 64, -60, 1, 5L, false);
        writeBuilding(out, "rot2_whole", -300, 64, -300, 2, 991L, true);
        writeSapling(out);
        out.writeByte(0);
        out.flush();

        File file = new File(dir, "population.bin.gz");
        File tmp = new File(dir, "population.bin.gz.new");
        try (GZIPOutputStream gz = new GZIPOutputStream(new FileOutputStream(tmp))) {
            gz.write(bytes.toByteArray());
        }
        if (file.exists() && !file.delete()) {
            throw new IOException("cannot replace " + file);
        }
        if (!tmp.renameTo(file)) {
            throw new IOException("cannot rename " + tmp);
        }
        System.err.println("wrote " + file + ": " + bytes.size() + " bytes before gzip, " + file.length() + " after");
    }

    /** One population scene's chunks whole, in the order made: int x z, blocks, data, heightmap, sky, block light. */
    static void dump(String name, File dir) throws IOException {
        RefLevel level = runScene(scene(name));
        File file = new File(dir, "java_" + name + ".bin.gz");
        try (DataOutputStream out = new DataOutputStream(new GZIPOutputStream(new FileOutputStream(file)))) {
            out.writeInt(level.source.made.size());
            for (int[] m : level.source.made) {
                LevelChunk c = level.source.chunks.get(key(m[0], m[1]));
                out.writeInt(m[0]);
                out.writeInt(m[1]);
                out.write(c.blocks);
                out.write(c.data.data);
                out.write(c.heightmap);
                out.write(c.skyLight.data);
                out.write(c.blockLight.data);
            }
        }
        System.err.println("wrote " + file);
    }

    // ---- Speed -------------------------------------------------------------------------------------------------

    /**
     * Times getChunk and postProcess of the overworld, seed 42, over the same 12 x 12 chunks made afresh each round
     * (light drained after each chunk, as everywhere here), and prints each round and the fastest. The first rounds
     * warm the JIT.
     */
    static void bench() {
        double bestTerrain = Double.MAX_VALUE;
        double bestPopulate = Double.MAX_VALUE;
        for (int round = 0; round < 12; round++) {
            RefLevel level = newLevel(0, 42L, true, false);
            TimedSource timed = new TimedSource(level.source.levelSource);
            level.source.levelSource = timed;
            long t0 = System.nanoTime();
            generate(level, 0, 0, 11, 11);
            long total = System.nanoTime() - t0;
            int made = level.source.made.size();
            double terrain = timed.terrainNanos / 1000.0 / made;
            double populate = timed.populateNanos / 1000.0 / timed.populated;
            System.out.printf("round %d: %d chunks, %d populated: getChunk %.0f us/chunk, postProcess %.0f us/chunk, all %.0f us/chunk%n",
                round, made, timed.populated, terrain, populate, total / 1000.0 / made);
            if (round >= 4) {
                bestTerrain = Math.min(bestTerrain, terrain);
                bestPopulate = Math.min(bestPopulate, populate);
            }
        }
        System.out.printf("fastest after warm-up: getChunk %.0f us/chunk, postProcess %.0f us/chunk%n", bestTerrain, bestPopulate);
    }

    static class TimedSource implements ChunkSource {
        final ChunkSource inner;
        long terrainNanos;
        long populateNanos;
        int populated;

        TimedSource(ChunkSource inner) {
            this.inner = inner;
        }

        public boolean hasChunk(int x, int z) {
            return this.inner.hasChunk(x, z);
        }

        public LevelChunk getChunk(int x, int z) {
            long t = System.nanoTime();
            LevelChunk c = this.inner.getChunk(x, z);
            this.terrainNanos += System.nanoTime() - t;
            return c;
        }

        public LevelChunk create(int x, int z) {
            return this.getChunk(x, z);
        }

        public void postProcess(ChunkSource parent, int x, int z) {
            long t = System.nanoTime();
            this.inner.postProcess(parent, x, z);
            this.populateNanos += System.nanoTime() - t;
            this.populated++;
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
            return "timed";
        }
    }

    // ---- Finding scenes ----------------------------------------------------------------------------------------

    static void find(long seed, int r, int regions) {
        RefLevel level = newLevel(0, seed, false, false);
        Map<String, List<String>> byBiome = new HashMap<>();
        for (int cx = -r; cx <= r; cx += 2) {
            for (int cz = -r; cz <= r; cz += 2) {
                Biome b = level.getBiomeSource().getBiome(cx * 16 + 16, cz * 16 + 16);
                byBiome.computeIfAbsent(b.name, k -> new ArrayList<>()).add(cx + "," + cz);
            }
        }
        for (Map.Entry<String, List<String>> e : byBiome.entrySet()) {
            List<String> v = e.getValue();
            System.out.println(e.getKey() + " (" + v.size() + "): " + String.join(" ", v.subList(0, Math.min(12, v.size()))));
        }
        RandomLevelSource terrain = (RandomLevelSource) level.source.levelSource;
        KonsentSites sites = new KonsentSites(level, terrain);
        for (int rx = -regions; rx < regions; rx++) {
            for (int rz = -regions; rz < regions; rz++) {
                KonsentBuilding b = sites.site(rx, rz);
                if (b != null) {
                    int[] bb = b.bounds();
                    System.out.println("site " + rx + "," + rz + ": origin " + b.worldX(0, 0) + " " + b.baseY() + " "
                        + b.worldZ(0, 0) + " rot " + b.rotation() + " bounds " + bb[0] + " " + bb[1] + " " + bb[2] + " "
                        + bb[3] + " chunks " + (bb[0] >> 4) + "," + (bb[1] >> 4) + " to " + (bb[2] >> 4) + "," + (bb[3] >> 4));
                }
            }
        }
    }

    // ---- Icons, so that tiles can be made ----------------------------------------------------------------------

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
            case "data" -> data(new File(args[1]));
            case "find" -> find(Long.parseLong(args[1]), Integer.parseInt(args[2]), Integer.parseInt(args[3]));
            case "bench" -> bench();
            case "dump" -> dump(args[1], new File(args[2]));
            default -> throw new IllegalArgumentException("mode: data, find, bench or dump");
        }
    }
}
