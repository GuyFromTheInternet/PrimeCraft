import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.lang.reflect.Field;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import com.mojang.nbt.CompoundTag;
import com.mojang.nbt.NbtIo;
import net.minecraft.Pos;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.EntityIO;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.Painting;
import net.minecraft.world.entity.animal.Chicken;
import net.minecraft.world.entity.animal.Cow;
import net.minecraft.world.entity.animal.Pig;
import net.minecraft.world.entity.animal.Sheep;
import net.minecraft.world.entity.animal.Squid;
import net.minecraft.world.entity.animal.Wolf;
import net.minecraft.world.entity.item.Boat;
import net.minecraft.world.entity.item.FallingTile;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.world.entity.item.Minecart;
import net.minecraft.world.entity.item.PrimedTnt;
import net.minecraft.world.entity.monster.Creeper;
import net.minecraft.world.entity.monster.Ghast;
import net.minecraft.world.entity.monster.Giant;
import net.minecraft.world.entity.monster.PigZombie;
import net.minecraft.world.entity.monster.Skeleton;
import net.minecraft.world.entity.monster.Slime;
import net.minecraft.world.entity.monster.Spider;
import net.minecraft.world.entity.monster.Zombie;
import net.minecraft.world.entity.projectile.Arrow;
import net.minecraft.world.entity.projectile.Snowball;
import net.minecraft.world.entity.projectile.ThrownEgg;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Explosion;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.MobSpawner;
import net.minecraft.world.level.chunk.ChunkSource;
import net.minecraft.world.level.chunk.EmptyLevelChunk;
import net.minecraft.world.level.chunk.LevelChunk;
import net.minecraft.world.level.dimension.Dimension;
import net.minecraft.world.level.pathfinder.Node;
import net.minecraft.world.level.pathfinder.Path;
import net.minecraft.world.level.storage.MemoryLevelStorage;
import net.minecraft.world.level.tile.Tile;

/**
 * Prints reference data for pc-world's entity parity tests (crates/world/tests/entity_parity.rs), from the Java game's
 * classes, drawing randoms as an exact run does. minecraft/bin predates util.Randoms, so the agent in agent/ seeds the
 * entity randoms and Math.random as it would (build it as agent/EntityRefAgent.java says):
 *
 *   JAVA="C:/Program Files/Java/jdk-25/bin/java.exe"
 *   CP="D:/Downoloads/MinecraftMod/minecraft/bin;target/entityref/agent.jar"
 *   RUN=("$JAVA" -javaagent:target/entityref/agent.jar -cp "$CP" tools/java-ref/EntityRef.java)
 *   "${RUN[@]}" scene | gzip -9n > crates/world/tests/data/entity_scene.txt.gz
 *   "${RUN[@]}" fight | gzip -9n > crates/world/tests/data/entity_fight.txt.gz
 *   "${RUN[@]}" math | gzip -9n > crates/world/tests/data/entity_math.txt.gz
 *   "${RUN[@]}" spawner | gzip -9n > crates/world/tests/data/mob_spawner.txt.gz
 *   "${RUN[@]}" bench [mobs] [ticks]
 *
 * Keep this file ASCII. Floats are raw bits in hex; doubles are Java's shortest decimal, which reads back exactly.
 *
 * scene: a headless level (an in-memory chunk source, as WorldRef's) of 7 x 7 chunks of test terrain: a grass floor
 * at y 63 with a pond, a wall, a rail line, slabs and stairs and random pillars and pits. The "spawn" lines say what
 * is made, in order; then every entity's place, motion, rotation and flags after each of 300 entity ticks; then each
 * entity's saved NBT and synched data; then paths found on the terrain; then each saved tag loaded and saved again.
 * The level random, Math.random's stand-in and the entity id counter start from known states. Nothing explodes: the
 * TNT's fuse is longer than the run.
 *
 * fight: the same, without the paths, for monsters round a player who stands still: they see it, chase it, hit it,
 * shoot at it and swell next to it, for 600 ticks. Creepers go off as src's Level.explode does in an exact run
 * (RefLevel.explode).
 *
 * spawner: natural spawning (MobSpawner.tick) on the same terrain in levels of several seeds, by day and night, in the
 * overworld and the nether, round one or two players: each tick's count, the mobs added (with their turn, rider and
 * colour) and the level random's next long; then a player in bed and MobSpawner.spawnNearSleepers (spawner_parity.rs).
 *
 * math: Math.atan2, Math.atan, Math.sin and Math.cos on edge cases and random arguments.
 */
public class EntityRef {
    static final StringBuilder out = new StringBuilder();

    static String f(float v) {
        return Integer.toHexString(Float.floatToRawIntBits(v));
    }

    static String d(double v) {
        return Double.toString(v);
    }

    static String b(boolean v) {
        return v ? "1" : "0";
    }

    static String hex(byte[] bytes) {
        StringBuilder s = new StringBuilder();
        for (byte x : bytes) {
            s.append(Character.forDigit(x >> 4 & 15, 16)).append(Character.forDigit(x & 15, 16));
        }
        return s.toString();
    }

    // ---- A headless level --------------------------------------------------------------------------------------

    static class MapSource implements ChunkSource {
        Level level;
        final Map<Long, LevelChunk> chunks = new HashMap<>();

        static long key(int x, int z) {
            return ((long) x << 32) ^ (z & 0xFFFFFFFFL);
        }

        public boolean hasChunk(int x, int z) {
            return this.chunks.containsKey(key(x, z));
        }

        /** A chunk that is not there reads as an empty one, made once: the spawner reads hundreds of them a tick. */
        final Map<Long, LevelChunk> empties = new HashMap<>();

        public LevelChunk getChunk(int x, int z) {
            LevelChunk c = this.chunks.get(key(x, z));
            return c != null ? c : this.empties.computeIfAbsent(key(x, z), k -> new EmptyLevelChunk(this.level, new byte[32768], x, z));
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
            return "EntityRef";
        }
    }

    static MapSource nextSource;

    static class RefLevel extends Level {
        MapSource source;

        RefLevel(long seed) {
            this(seed, 0);
        }

        RefLevel(long seed, int dimension) {
            super(new MemoryLevelStorage(), "ref", Dimension.getNew(dimension), seed);
        }

        protected ChunkSource createChunkSource() {
            this.source = nextSource;
            this.source.level = this;
            return this.source;
        }

        void put(LevelChunk chunk) {
            this.source.chunks.put(MapSource.key(chunk.x, chunk.z), chunk);
        }

        /**
         * src's Level.explode in an exact run: the explosion's random from util.Randoms.next(0x45), whose counter
         * resetRandoms sets to 0 (pc-world's tests set the exact run going after building their levels).
         */
        public Explosion explode(Entity source, double x, double y, double z, float r, boolean fire) {
            Explosion explosion = new Explosion(this, source, x, y, z, r);
            try {
                Field random = Explosion.class.getDeclaredField("random");
                random.setAccessible(true);
                random.set(explosion, new Random(mix(0x45L << 40 ^ explosions++)));
            } catch (Exception e) {
                throw new RuntimeException(e);
            }
            explosion.fire = fire;
            explosion.explode();
            explosion.addParticles(true);
            return explosion;
        }
    }

    /** A player that only stands there: no input, nothing in its hands. */
    static class RefPlayer extends Player {
        /** The stats every RefPlayer was awarded, by id, for AwardsRef. Nothing here prints them. */
        static final java.util.TreeMap<Integer, Integer> AWARDS = new java.util.TreeMap<>();

        RefPlayer(Level level) {
            super(level);
            this.name = "ref";
        }

        public void prepareForTick() {
        }

        public void awardStat(net.minecraft.stats.Stat stat, int count) {
            if (stat != null) {
                AWARDS.merge(stat.id, count, Integer::sum);
            }
        }
    }

    static RefLevel newLevel(long seed) {
        nextSource = new MapSource();
        return new RefLevel(seed);
    }

    // ---- Terrain -------------------------------------------------------------------------------------------------

    static final int STONE = 1, GRASS = 2, CALM_WATER = 9, SLAB = 44, STAIRS = 53, RAIL = 66;

    /** The test terrain's block at a place; entity_parity.rs's `terrain_block` is the same. */
    static int[][] obstacles;

    static void makeObstacles() {
        // 0: none, 1-3: a pillar that high, -1: a pit two deep.
        obstacles = new int[49][49];
        Random r = new Random(777L);
        for (int x = -24; x <= 24; x++) {
            for (int z = -24; z <= 24; z++) {
                int roll = r.nextInt(40);
                int o = 0;
                if (roll < 3) {
                    o = 1 + r.nextInt(3);
                } else if (roll == 3) {
                    o = -1;
                }
                obstacles[x + 24][z + 24] = o;
            }
        }
    }

    static boolean special(int x, int z) {
        boolean pond = x >= -14 && x <= -4 && z >= -14 && z <= -4;
        boolean wall = x == 4 && z >= -6 && z <= 6;
        boolean rail = x == 10 && z >= -12 && z <= 12;
        boolean steps = z == -8 && x >= 6 && x <= 12;
        boolean clear = Math.abs(x) <= 2 && Math.abs(z) <= 2;
        return pond || wall || rail || steps || clear;
    }

    static int block(int x, int y, int z) {
        boolean pond = x >= -14 && x <= -4 && z >= -14 && z <= -4;
        if (pond && y >= 59 && y <= 63) {
            return CALM_WATER;
        }
        if (y < 63) {
            return STONE;
        }
        if (y == 63) {
            if (!special(x, z) && Math.abs(x) <= 24 && Math.abs(z) <= 24 && obstacles[x + 24][z + 24] == -1) {
                return 0;
            }
            return GRASS;
        }
        if (x == 4 && z >= -6 && z <= 6 && y <= 65) {
            return STONE;
        }
        if (x == 10 && z >= -12 && z <= 12 && y == 64) {
            return RAIL;
        }
        if (z == -8 && x >= 6 && x <= 12 && y == 64) {
            return (x & 1) == 0 ? SLAB : STAIRS;
        }
        if (!special(x, z) && Math.abs(x) <= 24 && Math.abs(z) <= 24) {
            int o = obstacles[x + 24][z + 24];
            if (o > 0 && y < 64 + o) {
                return STONE;
            }
        }
        return 0;
    }

    static byte[] terrain(int cx, int cz) {
        byte[] blocks = new byte[32768];
        for (int x = 0; x < 16; x++) {
            for (int z = 0; z < 16; z++) {
                for (int y = 0; y < 128; y++) {
                    blocks[x << 11 | z << 7 | y] = (byte) block(cx * 16 + x, y, cz * 16 + z);
                }
            }
        }
        return blocks;
    }

    static RefLevel buildLevel() {
        makeObstacles();
        RefLevel level = newLevel(42L);
        for (int cx = -3; cx <= 3; cx++) {
            for (int cz = -3; cz <= 3; cz++) {
                LevelChunk c = new LevelChunk(level, terrain(cx, cz), cx, cz);
                level.put(c);
                c.recalcHeightmap();
            }
        }
        level.difficulty = 2;
        level.random.setSeed(4242L);
        return level;
    }

    // ---- Known random states ---------------------------------------------------------------------------------------

    static long mix(long z) {
        z = (z ^ z >>> 30) * 0xBF58476D1CE4E5B9L;
        z = (z ^ z >>> 27) * 0x94D049BB133111EBL;
        return z ^ z >>> 31;
    }

    /** util.Randoms' counter, as far as explosions take from it. */
    static long explosions;

    static void resetRandoms() throws Exception {
        Field counter = Entity.class.getDeclaredField("entityCounter");
        counter.setAccessible(true);
        counter.setInt(null, 0);
        EntityRefAgent.reset();
        explosions = 0;
    }

    // ---- Scene -------------------------------------------------------------------------------------------------------

    /** Makes an entity from a spawn line's words, as entity_parity.rs's `spawn` does. */
    static Entity spawn(Level level, String[] w) {
        double x = Double.parseDouble(w[2]);
        double y = Double.parseDouble(w[3]);
        double z = Double.parseDouble(w[4]);
        float yRot = Float.parseFloat(w[5]);
        Entity e;
        switch (w[1]) {
            case "Zombie" -> e = new Zombie(level);
            case "Skeleton" -> e = new Skeleton(level);
            case "Creeper" -> e = new Creeper(level);
            case "Spider" -> e = new Spider(level);
            case "Slime" -> e = new Slime(level);
            case "Ghast" -> e = new Ghast(level);
            case "PigZombie" -> e = new PigZombie(level);
            case "Giant" -> e = new Giant(level);
            case "Pig" -> e = new Pig(level);
            case "Sheep" -> e = new Sheep(level);
            case "Cow" -> e = new Cow(level);
            case "Chicken" -> e = new Chicken(level);
            case "Wolf" -> e = new Wolf(level);
            case "Squid" -> e = new Squid(level);
            case "Player" -> e = new RefPlayer(level);
            case "Item" -> {
                return new ItemEntity(level, x, y, z, new ItemInstance(Integer.parseInt(w[6]), Integer.parseInt(w[7]), 0));
            }
            case "Arrow", "Snowball", "ThrownEgg" -> {
                double xd = Double.parseDouble(w[6]);
                double yd = Double.parseDouble(w[7]);
                double zd = Double.parseDouble(w[8]);
                if (w[1].equals("Arrow")) {
                    Arrow a = new Arrow(level, x, y, z);
                    a.shoot(xd, yd, zd, 1.5F, 1.0F);
                    return a;
                } else if (w[1].equals("Snowball")) {
                    Snowball s = new Snowball(level, x, y, z);
                    s.shoot(xd, yd, zd, 1.5F, 1.0F);
                    return s;
                } else {
                    ThrownEgg t = new ThrownEgg(level, x, y, z);
                    t.shoot(xd, yd, zd, 1.5F, 1.0F);
                    return t;
                }
            }
            case "PrimedTnt" -> {
                PrimedTnt t = new PrimedTnt(level, x, y, z);
                t.life = 1000;
                return t;
            }
            case "FallingTile" -> {
                return new FallingTile(level, x, y, z, Integer.parseInt(w[6]));
            }
            case "Boat" -> {
                return new Boat(level, x, y, z);
            }
            case "Minecart" -> {
                Minecart m = new Minecart(level, x, y, z, Integer.parseInt(w[6]));
                m.zd = Double.parseDouble(w[7]);
                return m;
            }
            case "Painting" -> {
                return new Painting(level, (int) x, (int) y, (int) z, Integer.parseInt(w[6]));
            }
            default -> throw new IllegalArgumentException(w[1]);
        }
        e.moveTo(x, y, z, yRot, 0.0F);
        return e;
    }

    static final String[] SPAWNS = {
        "spawn Zombie 2.5 64.0 0.5 0.0",
        "spawn Skeleton -2.5 64.0 1.5 90.0",
        "spawn Creeper 1.5 64.0 -2.5 180.0",
        "spawn Spider 6.5 64.0 3.5 45.0",
        "spawn Slime -1.5 64.0 -1.5 0.0",
        "spawn PigZombie 0.5 64.0 6.5 270.0",
        "spawn Giant 14.5 64.0 14.5 0.0",
        "spawn Ghast 0.5 80.0 0.5 0.0",
        "spawn Pig -0.5 64.0 2.5 10.0",
        "spawn Sheep 3.5 64.0 -3.5 20.0",
        "spawn Sheep 1.5 64.0 -5.5 200.0",
        "spawn Cow -3.5 64.0 -0.5 30.0",
        "spawn Chicken 0.5 66.0 -0.5 40.0",
        "spawn Wolf 2.5 64.0 -2.5 50.0",
        "spawn Squid -8.5 61.0 -8.5 0.0",
        "spawn Item 1.5 65.0 1.5 0.0 260 3",
        "spawn Item -2.5 70.0 -6.5 0.0 4 64",
        "spawn Arrow 0.5 70.0 -1.5 0.0 0.3 0.2 0.5",
        "spawn Snowball -0.5 68.0 0.5 0.0 -0.4 0.3 0.1",
        "spawn ThrownEgg 0.5 67.0 0.5 0.0 0.2 0.1 -0.3",
        "spawn PrimedTnt 7.5 64.0 7.5 0.0",
        "spawn FallingTile 0.5 70.5 -9.5 0.0 12",
        "spawn Boat -8.0 63.0 -6.0 0.0",
        "spawn Minecart 10.5 64.0 -10.5 0.0 0 0.35",
        "spawn Painting 4 64 0 0.0 1",
    };

    static void line(Entity e, String key) {
        String name = e instanceof Player ? "Player" : e.getClass().getSimpleName();
        out.append(key).append(' ').append(e.entityId).append(' ').append(name)
            .append(' ').append(d(e.x)).append(' ').append(d(e.y)).append(' ').append(d(e.z))
            .append(' ').append(d(e.xd)).append(' ').append(d(e.yd)).append(' ').append(d(e.zd))
            .append(' ').append(f(e.yRot)).append(' ').append(f(e.xRot))
            .append(' ').append(b(e.onGround)).append(' ').append(b(e.horizontalCollision)).append(' ').append(b(e.removed))
            .append(' ').append(e instanceof Mob m ? Integer.toString(m.health) : "-")
            .append('\n');
    }

    static void saved(Entity e, String key) throws Exception {
        CompoundTag tag = new CompoundTag();
        String id = EntityIO.getEncodeId(e) == null ? null : EntityIO.getEncodeId(e);
        if (id == null) {
            return;
        }
        e.save(tag);
        String text = nbt(tag);
        out.append(key).append(' ').append(e.entityId).append(' ').append(text).append('\n');
        savedTags.add(new Object[]{key + " " + e.entityId, tag});
    }

    static String nbt(CompoundTag tag) throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        NbtIo.write(tag, new DataOutputStream(bytes));
        return hex(bytes.toByteArray());
    }

    /** Every tag `saved` wrote, with its line's key and id. */
    static final List<Object[]> savedTags = new java.util.ArrayList<>();

    /** Each saved tag loaded back with EntityIO.loadStatic and saved again. This comes last: loading makes entities. */
    static void reloads(Level level) throws Exception {
        for (Object[] s : savedTags) {
            Entity e = EntityIO.loadStatic((CompoundTag) s[1], level);
            CompoundTag tag = new CompoundTag();
            e.save(tag);
            out.append("reload ").append(s[0]).append(' ').append(nbt(tag)).append('\n');
        }
    }

    static void data(Entity e, String key) throws Exception {
        Field f = Entity.class.getDeclaredField("entityData");
        f.setAccessible(true);
        net.minecraft.world.entity.SynchedEntityData sd = (net.minecraft.world.entity.SynchedEntityData) f.get(e);
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        sd.packAll(new DataOutputStream(bytes));
        out.append(key).append(' ').append(e.entityId).append(' ').append(hex(bytes.toByteArray())).append('\n');
    }

    static final String[] FIGHT = {
        "spawn Player 0.5 64.0 0.5 0.0",
        "spawn Zombie 8.5 64.0 0.5 0.0",
        "spawn Skeleton -9.5 64.0 3.5 90.0",
        "spawn Creeper 0.5 64.0 -5.5 180.0",
        "spawn Spider 5.5 64.0 6.5 45.0",
        "spawn Slime -3.5 64.0 -2.5 0.0",
        "spawn PigZombie 3.5 64.0 -3.5 270.0",
        "spawn Ghast 0.5 80.0 18.5 0.0",
        "spawn Wolf -2.5 64.0 4.5 50.0",
        "spawn Zombie -12.5 64.0 12.5 0.0",
        "spawn Skeleton 14.5 64.0 -14.5 0.0",
        "spawn Item 0.5 65.0 1.5 0.0 264 2",
    };

    static void scene(String[] spawns, int ticks, boolean withPaths) throws Exception {
        RefLevel level = buildLevel();
        out.append("skydarken ").append(level.skyDarken).append('\n');
        resetRandoms();
        for (String s : spawns) {
            out.append(s).append('\n');
            Entity e = spawn(level, s.split(" "));
            out.append("added ").append(b(level.addEntity(e))).append('\n');
        }
        List<Entity> entities = level.entities;
        for (Entity e : entities) {
            data(e, "data0");
            saved(e, "nbt0");
        }
        for (int t = 1; t <= ticks; t++) {
            level.tickEntities();
            out.append("tick ").append(t).append('\n');
            for (Entity e : entities) {
                line(e, "e");
            }
        }
        for (Entity e : entities) {
            data(e, "data");
            saved(e, "nbt");
        }
        out.append("tile 0 64 -10 ").append(level.getTile(0, 64, -10)).append('\n');
        if (withPaths) {
            paths(level);
        }
        reloads(level);
    }

    /** Paths from a zombie's place to blocks round the terrain, as findPath(e, x, y, z, maxDist) gives them. */
    static void paths(Level level) throws Exception {
        resetRandoms();
        Zombie z = new Zombie(level);
        Random r = new Random(31337L);
        for (int i = 0; i < 60; i++) {
            double x = r.nextInt(40) - 20 + 0.5;
            double zz = r.nextInt(40) - 20 + 0.5;
            int tx = r.nextInt(40) - 20;
            int tz = r.nextInt(40) - 20;
            int ty = 64 + r.nextInt(3) - 1;
            float maxDist = 8.0F + r.nextInt(24);
            double y = level.getHeightmap((int) Math.floor(x), (int) Math.floor(zz));
            z.moveTo(x, y, zz, 0.0F, 0.0F);
            out.append("path ").append(d(x)).append(' ').append(d(y)).append(' ').append(d(zz)).append(' ')
                .append(tx).append(' ').append(ty).append(' ').append(tz).append(' ').append(f(maxDist));
            Path p = level.findPath(z, tx, ty, tz, maxDist);
            if (p == null) {
                out.append(" none\n");
                continue;
            }
            Field nodesField = Path.class.getDeclaredField("nodes");
            nodesField.setAccessible(true);
            Node[] nodes = (Node[]) nodesField.get(p);
            out.append(' ').append(nodes.length);
            for (Node n : nodes) {
                out.append(' ').append(n.x).append(',').append(n.y).append(',').append(n.z);
            }
            out.append('\n');
        }
    }

    // ---- Math ------------------------------------------------------------------------------------------------------

    static void math() {
        double[] edges = {0.0, -0.0, 1.0, -1.0, 0.5, -0.5, 1e-300, -1e-300, 1e300, Double.MIN_VALUE, Double.MAX_VALUE,
            Double.POSITIVE_INFINITY, Double.NEGATIVE_INFINITY, Double.NaN, 0.4375, 1.1875, 2.4375, 0.6875, 1e-9,
            7.0e18, 3.0, -3.0, Math.PI, -Math.PI};
        for (double y : edges) {
            out.append("atan ").append(d(y)).append(' ').append(d(Math.atan(y))).append('\n');
            for (double x : edges) {
                out.append("atan2 ").append(d(y)).append(' ').append(d(x)).append(' ').append(d(Math.atan2(y, x))).append('\n');
            }
        }
        Random r = new Random(5L);
        for (int i = 0; i < 4000; i++) {
            double y = r.nextGaussian() * Math.pow(10, r.nextInt(7) - 3);
            double x = r.nextGaussian() * Math.pow(10, r.nextInt(7) - 3);
            out.append("atan2 ").append(d(y)).append(' ').append(d(x)).append(' ').append(d(Math.atan2(y, x))).append('\n');
            out.append("atan ").append(d(y)).append(' ').append(d(Math.atan(y))).append('\n');
        }
        for (int i = 0; i < 4000; i++) {
            double a = (r.nextDouble() * 2.0 - 1.0) * 720.0 * Math.PI / 180.0;
            out.append("sincos ").append(d(a)).append(' ').append(d(Math.sin(a))).append(' ').append(d(Math.cos(a))).append('\n');
        }
    }

    // ---- Natural spawning (WP11b) ------------------------------------------------------------------------------------

    /** The terrain in a level of this seed and dimension (0 the overworld, -1 the nether), as buildLevel makes it. */
    static RefLevel buildLevel(long seed, int dimension) {
        makeObstacles();
        nextSource = new MapSource();
        RefLevel level = new RefLevel(seed, dimension);
        for (int cx = -3; cx <= 3; cx++) {
            for (int cz = -3; cz <= 3; cz++) {
                LevelChunk c = new LevelChunk(level, terrain(cx, cz), cx, cz);
                level.put(c);
                c.recalcHeightmap();
            }
        }
        level.difficulty = 2;
        level.random.setSeed(4242L);
        return level;
    }

    /** Prints the entities added since the first `seen`; gives how many there are now. */
    static int added(Level level, int seen) {
        List<Entity> entities = level.entities;
        for (int i = seen; i < entities.size(); i++) {
            Entity e = entities.get(i);
            out.append("m ").append(e.entityId).append(' ').append(EntityIO.getEncodeId(e)).append(' ').append(d(e.x))
                .append(' ').append(d(e.y)).append(' ').append(d(e.z)).append(' ').append(f(e.yRot)).append(' ')
                .append(e.riding == null ? -1 : e.riding.entityId).append(' ')
                .append(e instanceof Sheep s ? Integer.toString(s.getColor()) : "-").append('\n');
        }
        return entities.size();
    }

    /**
     * One spawning scene: the terrain in a level of `seed` and `dimension`, its random seeded with `randomSeed`, the
     * sky as dark as `skyDarken`, the world spawn at `spawn`, players standing at `players`; MobSpawner.tick `ticks`
     * times; then, with `bed` (x, y, z of its foot, facing +z), a bed there, the first player sleeping in it and
     * MobSpawner.spawnNearSleepers four times.
     */
    static void spawnerScene(long seed, int dimension, long randomSeed, int skyDarken, int[] spawn, double[][] players,
        int ticks, int[] bed) throws Exception {
        RefLevel level = buildLevel(seed, dimension);
        level.random.setSeed(randomSeed);
        level.skyDarken = skyDarken;
        level.setSpawnPos(new Pos(spawn[0], spawn[1], spawn[2]));
        out.append("level ").append(seed).append(' ').append(dimension).append(' ').append(randomSeed).append(' ')
            .append(skyDarken).append(' ').append(spawn[0]).append(' ').append(spawn[1]).append(' ').append(spawn[2])
            .append('\n');
        resetRandoms();
        for (double[] p : players) {
            RefPlayer player = new RefPlayer(level);
            player.moveTo(p[0], p[1], p[2], 0.0F, 0.0F);
            level.addEntity(player);
            out.append("player ").append(d(p[0])).append(' ').append(d(p[1])).append(' ').append(d(p[2])).append('\n');
        }
        int seen = level.entities.size();
        for (int t = 0; t < ticks; t++) {
            out.append("tick ").append(MobSpawner.tick(level, true, true)).append('\n');
            seen = added(level, seen);
            out.append("rand ").append(level.random.nextLong()).append('\n');
        }
        if (bed != null) {
            int x = bed[0];
            int y = bed[1];
            int z = bed[2];
            level.setTileAndDataNoUpdate(x, y, z, Tile.bed.id, 0);
            level.setTileAndDataNoUpdate(x, y, z + 1, Tile.bed.id, 8);
            out.append("bed ").append(x).append(' ').append(y).append(' ').append(z).append('\n');
            for (int i = 0; i < 4; i++) {
                Player sleeper = level.players.get(0);
                out.append("sleep ").append(sleeper.startSleepInBed(x, y, z + 1).ordinal()).append('\n');
                out.append("sleepers ").append(b(MobSpawner.spawnNearSleepers(level, level.players))).append('\n');
                seen = added(level, seen);
                for (Player p : level.players) {
                    out.append("p ").append(p.entityId).append(' ').append(d(p.x)).append(' ').append(d(p.y)).append(' ')
                        .append(d(p.z)).append(' ').append(b(p.isSleeping())).append('\n');
                }
                out.append("rand ").append(level.random.nextLong()).append('\n');
            }
        }
    }

    /** The spawning scenes, in one run: MobSpawner's set of chunks is static, and carries its table from one to the next. */
    static void spawner() throws Exception {
        spawnerScene(42L, 0, 4242L, 0, new int[]{0, 64, 0}, new double[][]{{0.5, 64.0, 0.5}}, 40, new int[]{1, 64, 0});
        spawnerScene(42L, 0, 4242L, 11, new int[]{1000, 64, 1000}, new double[][]{{20.5, 64.0, -20.5}}, 100,
            new int[]{20, 64, -22});
        spawnerScene(7L, 0, 4242L, 11, new int[]{-30, 64, 30}, new double[][]{{-30.5, 64.0, -30.5}, {30.5, 64.0, 30.5}},
            60, new int[]{-31, 64, -32});
        spawnerScene(123456789L, 0, 4242L, 11, new int[]{0, 64, 0}, new double[][]{{0.5, 64.0, 40.5}}, 60, null);
        spawnerScene(42L, -1, 4242L, 0, new int[]{0, 64, 0}, new double[][]{{0.5, 64.0, 0.5}}, 80, null);
        // A spider jockey: this random gives one within 120 ticks.
        spawnerScene(99L, 0, 4244L, 11, new int[]{1000, 64, 1000}, new double[][]{{0.5, 64.0, 0.5}}, 120, null);
    }

    // ---- Benchmark ---------------------------------------------------------------------------------------------------

    /** Ticks `mobs` mobs (a mix of animals and monsters) on the test terrain, and prints the time per entity tick. */
    static void bench(int mobs, int ticks) throws Exception {
        RefLevel level = buildLevel();
        resetRandoms();
        String[] kinds = {"Zombie", "Skeleton", "Creeper", "Spider", "Pig", "Sheep", "Cow", "Chicken"};
        Random r = new Random(1L);
        for (int i = 0; i < mobs; i++) {
            String kind = kinds[i % kinds.length];
            double x = r.nextInt(40) - 20 + 0.5;
            double z = r.nextInt(40) - 20 + 0.5;
            Entity e = spawn(level, new String[]{"spawn", kind, d(x), "70.0", d(z), "0.0"});
            level.addEntity(e);
        }
        // Warm up, so the JIT has compiled the tick before the timing.
        for (int t = 0; t < ticks; t++) {
            level.tickEntities();
        }
        long count = 0;
        long start = System.nanoTime();
        for (int t = 0; t < ticks; t++) {
            count += level.entities.size();
            level.tickEntities();
        }
        long ns = System.nanoTime() - start;
        // The places summed in list order: the same number from both games shows they did the same work.
        double places = 0.0;
        for (Object o : level.entities) {
            Entity e = (Entity) o;
            places += e.x + e.y + e.z;
        }
        out.append("java ").append(level.entities.size()).append(" entities, ").append(ticks).append(" ticks: ")
            .append(String.format(java.util.Locale.ROOT, "%.1f", (double) ns / count))
            .append(" ns per entity tick, places ").append(d(places)).append('\n');
    }

    /**
     * Times explosions and spawning ticks, as pc-world's `explode_spawn` benchmark does (WP11b). Explosions: TNT's
     * blast (r 4) on the terrain's floor at 81 places 12 blocks apart, the whole blast (Level.explode); `rounds` levels
     * to warm up, then `rounds` levels timed. Spawning: the night scene (seed 42, one player), MobSpawner.tick 100
     * times from no mobs; `rounds` scenes to warm up, then `rounds` timed. The sums of the blocks left and of the mobs'
     * places show both games did the same work.
     */
    static void benchExplodeSpawn(int rounds) throws Exception {
        long blastNs = 0;
        long blasts = 0;
        long blockSum = 0;
        for (int round = -rounds; round < rounds; round++) {
            RefLevel level = buildLevel();
            resetRandoms();
            long start = System.nanoTime();
            for (int x = -48; x <= 48; x += 12) {
                for (int z = -48; z <= 48; z += 12) {
                    level.explode(null, x + 0.5, 64.5, z + 0.5, 4.0F, false);
                }
            }
            long ns = System.nanoTime() - start;
            if (round >= 0) {
                blastNs += ns;
                blasts += 81;
            }
            blockSum = 0;
            for (int x = -56; x < 56; x++) {
                for (int z = -56; z < 56; z++) {
                    for (int y = 55; y < 70; y++) {
                        blockSum += (long) level.getTile(x, y, z) * (x * 31 + z * 17 + y);
                    }
                }
            }
        }
        out.append("java explosion: ").append(String.format(java.util.Locale.ROOT, "%.1f", blastNs / 1000.0 / blasts))
            .append(" us per blast, blocks ").append(blockSum).append('\n');

        long tickNs = 0;
        long ticks = 0;
        double places = 0.0;
        for (int round = -rounds; round < rounds; round++) {
            RefLevel level = buildLevel(42L, 0);
            level.skyDarken = 11;
            level.setSpawnPos(new Pos(1000, 64, 1000));
            resetRandoms();
            RefPlayer player = new RefPlayer(level);
            player.moveTo(20.5, 64.0, -20.5, 0.0F, 0.0F);
            level.addEntity(player);
            long start = System.nanoTime();
            for (int t = 0; t < 100; t++) {
                MobSpawner.tick(level, true, true);
            }
            long ns = System.nanoTime() - start;
            if (round >= 0) {
                tickNs += ns;
                ticks += 100;
            }
            places = 0.0;
            for (Entity e : level.entities) {
                places += e.x + e.y + e.z;
            }
        }
        out.append("java spawning: ").append(String.format(java.util.Locale.ROOT, "%.1f", tickNs / 1000.0 / ticks))
            .append(" us per tick, places ").append(d(places)).append('\n');
    }

    public static void main(String[] args) throws Exception {
        java.io.PrintStream stdout = System.out;
        System.setOut(new java.io.PrintStream(java.io.OutputStream.nullOutputStream()));
        Tile.tiles[1].getClass();
        Item.items[256].getClass();
        System.setOut(stdout);
        String mode = args.length > 0 ? args[0] : "scene";
        switch (mode) {
            case "scene" -> scene(SPAWNS, 300, true);
            case "fight" -> scene(FIGHT, 600, false);
            case "math" -> math();
            case "spawner" -> spawner();
            case "benchexplode" -> benchExplodeSpawn(args.length > 1 ? Integer.parseInt(args[1]) : 20);
            case "bench" -> bench(args.length > 1 ? Integer.parseInt(args[1]) : 1000, args.length > 2 ? Integer.parseInt(args[2]) : 200);
            default -> throw new IllegalArgumentException("mode: scene, fight, math, spawner or bench");
        }
        System.out.print(out);
    }
}
