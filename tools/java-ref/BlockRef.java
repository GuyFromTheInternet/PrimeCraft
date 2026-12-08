import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.lang.reflect.Field;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import com.mojang.nbt.CompoundTag;
import com.mojang.nbt.NbtIo;
import net.minecraft.world.Container;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.EntityIO;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.animal.Pig;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.world.entity.item.Minecart;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.entity.projectile.Fireball;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.Explosion;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelListener;
import net.minecraft.world.level.PortalForcer;
import net.minecraft.world.level.chunk.ChunkSource;
import net.minecraft.world.level.chunk.EmptyLevelChunk;
import net.minecraft.world.level.chunk.LevelChunk;
import net.minecraft.world.level.dimension.Dimension;
import net.minecraft.world.level.storage.MemoryLevelStorage;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.level.tile.entity.DispenserTileEntity;
import net.minecraft.world.level.tile.entity.FurnaceTileEntity;
import net.minecraft.world.level.tile.entity.MobSpawnerTileEntity;
import net.minecraft.world.level.tile.entity.MusicTileEntity;
import net.minecraft.world.level.tile.entity.PistonPieceEntity;
import net.minecraft.world.level.tile.entity.RecordPlayerTileEntity;
import net.minecraft.world.level.tile.entity.SignTileEntity;
import net.minecraft.world.level.tile.entity.TileEntity;

/**
 * Prints reference data for pc-world's block parity test (crates/world/tests/block_parity.rs): scripted scenes of
 * block behaviour, run on the Java game's classes. Build the agent as agent/EntityRefAgent.java says, then:
 *
 *   JAVA="C:/Program Files/Java/jdk-25/bin/java.exe"
 *   CP="D:/Downoloads/MinecraftMod/minecraft/bin;target/entityref/agent.jar"
 *   RUN=("$JAVA" -javaagent:target/entityref/agent.jar -cp "$CP" tools/java-ref/BlockRef.java)
 *   "${RUN[@]}" scenes tools/java-ref/blockscenes | gzip -9n > crates/world/tests/data/block_scenes.txt.gz
 *   "${RUN[@]}" bench tools/java-ref/blockscenes/bench_water.txt [runs]
 *   "${RUN[@]}" bench tools/java-ref/blockscenes/bench_redstone.txt [runs]
 *
 * Keep this file ASCII. Floats are raw bits in hex; doubles are Java's shortest decimal, which reads back exactly.
 *
 * A scene is a script (blockscenes/*.txt, run in name order). "scenes" prints each command as it runs, with
 * "repeat" blocks and "ticks n" written out, and after it, lines starting with "=" for what it did:
 *
 *   =b x y z tile data         a block in the scene's box that changed (x, then y, then z)
 *   =e id class x y z [item count aux]   every entity in the level, after a tick, in the level's order
 *   =s name x y z volume pitch a sound
 *   =v type x y z data         a level event
 *   =p name x y z xa ya za     a particle, while "particles" is on
 *   =c x y z                   a block change the listeners heard (tileChanged), while "changes" is on
 *   =m id class x y z xd yd zd yRot health removed   every entity, for "entities" ("-" for no health)
 *   =r value                   the level random's next long, for "rand"
 *   =t x y z yRot xRot xd yd zd   where "portal" put its entity, and its motion
 *   =nbt hex hex2              a block entity saved, and that tag loaded (TileEntity.loadStatic) and saved again;
 *                              "=nbt none" where there is none
 *
 * A scene runs on 8 x 8 chunks (x and z from -64 to 63): bedrock at y 0, stone to y 62, grass at y 63, air above,
 * heightmaps made and the light settled. Before each scene the randoms start from known states: the entity id counter
 * and the agent's shared generator start again, the level random, the chest's, dispenser's and furnaces' randoms
 * take fixed seeds, and the torches' list of recent toggles (a static field) is emptied.
 *
 * Explosions run as src's Level.explode does in an exact run: the explosion's random is util.Randoms.next(0x45), the
 * next of a sequence counted from the scene's start. pc-world's scene starts it at 2, as its level has made the two
 * furnace randoms (FurnaceTile's Randoms.next(0x46)), and so does this (RefLevel.explode). A dispenser takes a number
 * from the same sequence in an exact run; no scene with an explosion makes one. A PortalForcer takes its random from
 * the same sequence too (util.Randoms.next(0x50)).
 *
 * A tick is: the clock on by one, the due scheduled ticks (tickPendingTicks), the scene's random ticks, the entities
 * and block entities (tickEntities), and the light settled. The random ticks stand in for Level.tickTiles, which
 * needs players and draws for weather: "rtick" names a box and a count, and each tick picks that many places in the
 * box with tickTiles' generator (v = v * 3 + 1013904223, r = v >> 2) and ticks the block there with the level random
 * if Tile.shouldTick says it ticks.
 *
 * Commands:
 *   scene <name>                          a new level
 *   box x0 y0 z0 x1 y1 z1                 the box whose changes are printed
 *   fill x0 y0 z0 x1 y1 z1 tile data      setTileAndDataNoUpdate over the box, x then y then z
 *   set x y z tile data                   setTileAndData
 *   face x y z face                       the block's setPlacedOnFace
 *   by x y z px py pz yRot                the player moves to (px, py, pz) and places the block (setPlacedBy)
 *   use x y z                             the player uses the block
 *   attack x y z                          the player hits the block (attack)
 *   break x y z                           the player breaks the block: setTile 0, then destroy and playerDestroy
                                           with the block's data, if the block changed
 *   item x y z slot id count aux          an item into the container there
 *   drop x y z id count aux               an item entity, added to the level
 *   cart x y z xd zd                      a minecart moving at (xd, 0, zd), added to the level
 *   berandom x y z seed                   the dispenser's random there, seeded
 *   sign x y z l1 l2 l3 l4                the sign's lines ("_" is an empty line, "~" a space)
 *   spawner x y z entityId delay
 *   note x y z note
 *   record x y z record
 *   furnace x y z litTime litDuration tickCount
 *   piece x y z blockId data facing extending progressBits   a piston piece's block entity at the place
 *   lights                                settle the light
 *   rtick x0 y0 z0 x1 y1 z1 count         random ticks per tick (count 0 stops them)
 *   tick, ticks n                         game ticks
 *   repeat n ... end                      the lines between, n times
 *   nbt x y z                             the block entity there, saved and reloaded
 *   explode x y z r fire                  level.explode(null, x, y, z, r, fire != 0)
 *   explodeby id r fire                   the entity with that id explodes where it is, as a creeper does
 *                                         (level.explode(e, e.x, e.y, e.z, r, fire)), then is removed
 *   mob name x y z yRot                   EntityIO.newEntity(name), moved there, added to the level
 *   player x y z                          another RefPlayer, there, added to the level
 *   fireball x y z xa ya za               new Fireball(level, x, y, z, xa, ya, za), added to the level
 *   difficulty n                          the level's difficulty
 *   particles                             particles printed from now on, or no longer
 *   changes                               block changes the listeners hear printed from now on, or no longer
 *   entities                              every entity's place, motion, turn and health
 *   rand                                  the level random's next long
 *   portal x y z yRot                     a pig (not in the level) there, turned yRot, looking down and moving, put
 *                                         through a new PortalForcer (force: to the nearest portal, built if none)
 *
 * "bench" runs one script without printing, then again `runs` times, and prints the time of each run's ticks and a
 * hash of the blocks after it (blockHash), to show pc-world's benchmark did the same work.
 */
public class BlockRef {
    static final StringBuilder out = new StringBuilder();

    static String f(float v) {
        return Integer.toHexString(Float.floatToRawIntBits(v));
    }

    static String d(double v) {
        return Double.toString(v);
    }

    static String hex(byte[] bytes) {
        StringBuilder sb = new StringBuilder();
        for (byte b : bytes) {
            sb.append(Character.forDigit(b >> 4 & 15, 16)).append(Character.forDigit(b & 15, 16));
        }
        return sb.toString();
    }

    static byte[] unhex(String s) {
        byte[] b = new byte[s.length() / 2];
        for (int i = 0; i < b.length; i++) {
            b[i] = (byte) Integer.parseInt(s.substring(i * 2, i * 2 + 2), 16);
        }
        return b;
    }

    // ---- A headless level ----------------------------------------------------------------------------------------

    static class MapSource implements ChunkSource {
        Level level;
        final Map<Long, LevelChunk> chunks = new HashMap<>();

        static long key(int x, int z) {
            return ((long) x << 32) ^ (z & 0xFFFFFFFFL);
        }

        public boolean hasChunk(int x, int z) {
            return this.chunks.containsKey(key(x, z));
        }

        /** A chunk that is not there reads as an empty one, made once: a portal's search reads millions of them. */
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
            return "BlockRef";
        }
    }

    static MapSource nextSource;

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

        /** src's Level.explode in an exact run: the explosion's random from util.Randoms.next(0x45). */
        public Explosion explode(Entity source, double x, double y, double z, float r, boolean fire) {
            Explosion explosion = new Explosion(this, source, x, y, z, r);
            try {
                field(Explosion.class, "random").set(explosion, new Random(mix(0x45L << 40 ^ randomsCounter++)));
            } catch (Exception e) {
                throw new RuntimeException(e);
            }
            explosion.fire = fire;
            explosion.explode();
            explosion.addParticles(true);
            return explosion;
        }
    }

    /** A player that only stands where it is put: no input, nothing in its hands, not in the level. */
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

    /** Hears the sounds and level events, to print after each command. */
    static class Ear implements LevelListener {
        final List<String> heard = new ArrayList<>();

        public void tileChanged(int x, int y, int z) {
            if (changes) {
                this.heard.add("=c " + x + " " + y + " " + z);
            }
        }

        public void setTilesDirty(int x0, int y0, int z0, int x1, int y1, int z1) {
        }

        public void playSound(String name, double x, double y, double z, float volume, float pitch) {
            this.heard.add("=s " + name + " " + d(x) + " " + d(y) + " " + d(z) + " " + f(volume) + " " + f(pitch));
        }

        public void addParticle(String name, double x, double y, double z, double xa, double ya, double za) {
            if (particles) {
                this.heard.add("=p " + name + " " + d(x) + " " + d(y) + " " + d(z) + " " + d(xa) + " " + d(ya) + " " + d(za));
            }
        }

        public void entityAdded(Entity e) {
        }

        public void entityRemoved(Entity e) {
        }

        public void skyColorChanged() {
        }

        public void playStreamingMusic(String name, int x, int y, int z) {
        }

        public void tileEntityChanged(int x, int y, int z, TileEntity te) {
        }

        public void levelEvent(Player source, int type, int x, int y, int z, int data) {
            this.heard.add("=v " + type + " " + x + " " + y + " " + z + " " + data);
        }
    }

    // ---- The scene's state ---------------------------------------------------------------------------------------

    static RefLevel level;
    static RefPlayer player;
    static Ear ear;
    static int[] box;
    static int[] snap;
    static int[] rbox;
    static int rcount;
    static int rv;
    static boolean print = true;
    static boolean particles;
    static boolean changes;
    /** util.Randoms' counter in an exact run, from the scene's start. */
    static long randomsCounter;

    static long mix(long z) {
        z = (z ^ z >>> 30) * 0xBF58476D1CE4E5B9L;
        z = (z ^ z >>> 27) * 0x94D049BB133111EBL;
        return z ^ z >>> 31;
    }

    /** The class name the data uses: Java's simple name, and "Player" for any player. */
    static String className(Entity e) {
        return e instanceof Player ? "Player" : e.getClass().getSimpleName();
    }

    static Entity entity(int id) {
        for (Entity e : level.entities) {
            if (e.entityId == id) {
                return e;
            }
        }
        throw new IllegalArgumentException("no entity " + id);
    }

    static int baseBlock(int y) {
        if (y == 0) {
            return 7;
        }
        if (y < 63) {
            return 1;
        }
        return y == 63 ? 2 : 0;
    }

    static Field field(Class<?> c, String name) throws Exception {
        Field f = c.getDeclaredField(name);
        f.setAccessible(true);
        return f;
    }

    static void newScene() throws Exception {
        field(Entity.class, "entityCounter").setInt(null, 0);
        EntityRefAgent.reset();
        nextSource = new MapSource();
        level = new RefLevel(42L);
        byte[] blocks = new byte[32768];
        for (int i = 0; i < blocks.length; i++) {
            blocks[i] = (byte) baseBlock(i & 127);
        }
        for (int cx = -4; cx <= 3; cx++) {
            for (int cz = -4; cz <= 3; cz++) {
                LevelChunk c = new LevelChunk(level, blocks.clone(), cx, cz);
                level.put(c);
                c.recalcHeightmap();
            }
        }
        while (level.updateLights()) {
        }
        level.random.setSeed(4242L);
        field(Tile.chest.getClass(), "random").set(Tile.chest, new Random(101L));
        field(Tile.dispenser.getClass(), "random").set(Tile.dispenser, new Random(102L));
        field(Tile.furnace.getClass(), "random").set(Tile.furnace, new Random(103L));
        field(Tile.furnace_lit.getClass(), "random").set(Tile.furnace_lit, new Random(104L));
        ((List<?>) field(Tile.notGate_on.getClass(), "recentToggles").get(null)).clear();
        player = new RefPlayer(level);
        ear = new Ear();
        level.addListener(ear);
        box = null;
        snap = null;
        rbox = null;
        rcount = 0;
        rv = 12345;
        particles = false;
        changes = false;
        randomsCounter = 2;
    }

    static int[] takeSnap() {
        int[] s = new int[(box[3] - box[0] + 1) * (box[4] - box[1] + 1) * (box[5] - box[2] + 1)];
        int i = 0;
        for (int x = box[0]; x <= box[3]; x++) {
            for (int y = box[1]; y <= box[4]; y++) {
                for (int z = box[2]; z <= box[5]; z++) {
                    s[i++] = level.getTile(x, y, z) << 4 | level.getData(x, y, z);
                }
            }
        }
        return s;
    }

    /** Prints what the last command did: the box's changes, the entities after a tick, the sounds and events. */
    static void results(boolean entities) {
        if (box != null) {
            int[] now = takeSnap();
            int i = 0;
            for (int x = box[0]; x <= box[3]; x++) {
                for (int y = box[1]; y <= box[4]; y++) {
                    for (int z = box[2]; z <= box[5]; z++) {
                        if (now[i] != snap[i] && print) {
                            out.append("=b ").append(x).append(' ').append(y).append(' ').append(z).append(' ')
                                .append(now[i] >> 4).append(' ').append(now[i] & 15).append('\n');
                        }
                        i++;
                    }
                }
            }
            snap = now;
        }
        if (entities && print) {
            for (Entity e : level.entities) {
                out.append("=e ").append(e.entityId).append(' ').append(className(e)).append(' ')
                    .append(d(e.x)).append(' ').append(d(e.y)).append(' ').append(d(e.z));
                if (e instanceof ItemEntity item) {
                    out.append(' ').append(item.item.id).append(' ').append(item.item.count).append(' ')
                        .append(item.item.getAuxValue());
                }
                out.append('\n');
            }
        }
        if (print) {
            for (String h : ear.heard) {
                out.append(h).append('\n');
            }
        }
        ear.heard.clear();
    }

    static void tick() {
        level.setTime(level.getTime() + 1L);
        level.tickPendingTicks(false);
        if (rbox != null) {
            int w = rbox[3] - rbox[0] + 1;
            int h = rbox[4] - rbox[1] + 1;
            int dd = rbox[5] - rbox[2] + 1;
            for (int i = 0; i < rcount; i++) {
                rv = rv * 3 + 1013904223;
                int r = rv >> 2;
                int x = rbox[0] + Math.floorMod(r, w);
                int z = rbox[2] + Math.floorMod(r >> 8, dd);
                int y = rbox[1] + Math.floorMod(r >> 16, h);
                int t = level.getTile(x, y, z);
                if (Tile.shouldTick[t]) {
                    Tile.tiles[t].tick(level, x, y, z, level.random);
                }
            }
        }
        level.tickEntities();
        while (level.updateLights()) {
        }
    }

    /** The blocks of x and z from -64 to 63 and y from 58 to 80, as `h = h * 31 + (tile << 4 | data)`. */
    static int blockHash() {
        int h = 1;
        for (int x = -64; x < 64; x++) {
            for (int y = 58; y <= 80; y++) {
                for (int z = -64; z < 64; z++) {
                    h = h * 31 + (level.getTile(x, y, z) << 4 | level.getData(x, y, z));
                }
            }
        }
        return h;
    }

    static String nbt(TileEntity te) throws Exception {
        CompoundTag tag = new CompoundTag();
        te.save(tag);
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        NbtIo.write(tag, new DataOutputStream(bytes));
        return hex(bytes.toByteArray());
    }

    static String text(String s) {
        return s.equals("_") ? "" : s.replace('~', ' ');
    }

    /** Runs one command (already split into words) and prints what it did. */
    static void exec(String[] w) throws Exception {
        int[] n = new int[w.length];
        for (int i = 1; i < w.length; i++) {
            try {
                n[i] = Integer.parseInt(w[i]);
            } catch (NumberFormatException e) {
                n[i] = 0;
            }
        }
        boolean entities = false;
        switch (w[0]) {
            case "scene" -> newScene();
            case "box" -> {
                box = new int[]{n[1], n[2], n[3], n[4], n[5], n[6]};
                snap = takeSnap();
            }
            case "fill" -> {
                for (int x = n[1]; x <= n[4]; x++) {
                    for (int y = n[2]; y <= n[5]; y++) {
                        for (int z = n[3]; z <= n[6]; z++) {
                            level.setTileAndDataNoUpdate(x, y, z, n[7], n[8]);
                        }
                    }
                }
            }
            case "set" -> level.setTileAndData(n[1], n[2], n[3], n[4], n[5]);
            case "face" -> Tile.tiles[level.getTile(n[1], n[2], n[3])].setPlacedOnFace(level, n[1], n[2], n[3], n[4]);
            case "by" -> {
                player.moveTo(Double.parseDouble(w[4]), Double.parseDouble(w[5]), Double.parseDouble(w[6]),
                    Float.parseFloat(w[7]), 0.0F);
                Tile.tiles[level.getTile(n[1], n[2], n[3])].setPlacedBy(level, n[1], n[2], n[3], player);
            }
            case "use" -> {
                int t = level.getTile(n[1], n[2], n[3]);
                if (t > 0) {
                    Tile.tiles[t].use(level, n[1], n[2], n[3], player);
                }
            }
            case "attack" -> {
                int t = level.getTile(n[1], n[2], n[3]);
                if (t > 0) {
                    Tile.tiles[t].attack(level, n[1], n[2], n[3], player);
                }
            }
            case "break" -> {
                int t = level.getTile(n[1], n[2], n[3]);
                int data = level.getData(n[1], n[2], n[3]);
                if (level.setTile(n[1], n[2], n[3], 0) && t > 0) {
                    Tile.tiles[t].destroy(level, n[1], n[2], n[3], data);
                    Tile.tiles[t].playerDestroy(level, player, n[1], n[2], n[3], data);
                }
            }
            case "item" -> ((Container) level.getTileEntity(n[1], n[2], n[3]))
                .setItem(n[4], new ItemInstance(n[5], n[6], n[7]));
            case "drop" -> level.addEntity(new ItemEntity(level, Double.parseDouble(w[1]), Double.parseDouble(w[2]),
                Double.parseDouble(w[3]), new ItemInstance(n[4], n[5], n[6])));
            case "cart" -> {
                Minecart cart = new Minecart(level, Double.parseDouble(w[1]), Double.parseDouble(w[2]),
                    Double.parseDouble(w[3]), 0);
                cart.xd = Double.parseDouble(w[4]);
                cart.zd = Double.parseDouble(w[5]);
                level.addEntity(cart);
            }
            case "berandom" -> field(DispenserTileEntity.class, "random")
                .set(level.getTileEntity(n[1], n[2], n[3]), new Random(Long.parseLong(w[4])));
            case "sign" -> {
                SignTileEntity sign = (SignTileEntity) level.getTileEntity(n[1], n[2], n[3]);
                for (int i = 0; i < 4; i++) {
                    sign.messages[i] = text(w[4 + i]);
                }
            }
            case "spawner" -> {
                MobSpawnerTileEntity s = (MobSpawnerTileEntity) level.getTileEntity(n[1], n[2], n[3]);
                s.setEntityId(w[4]);
                s.spawnDelay = n[5];
            }
            case "note" -> ((MusicTileEntity) level.getTileEntity(n[1], n[2], n[3])).note = (byte) n[4];
            case "record" -> ((RecordPlayerTileEntity) level.getTileEntity(n[1], n[2], n[3])).record = n[4];
            case "furnace" -> {
                FurnaceTileEntity fe = (FurnaceTileEntity) level.getTileEntity(n[1], n[2], n[3]);
                fe.litTime = n[4];
                fe.litDuration = n[5];
                fe.tickCount = n[6];
            }
            case "piece" -> {
                PistonPieceEntity p = new PistonPieceEntity(n[4], n[5], n[6], n[7] != 0, false);
                float progress = Float.intBitsToFloat((int) Long.parseLong(w[8], 16));
                field(PistonPieceEntity.class, "progress").setFloat(p, progress);
                field(PistonPieceEntity.class, "nextProgress").setFloat(p, progress);
                level.setTileEntity(n[1], n[2], n[3], p);
            }
            case "lights" -> {
                while (level.updateLights()) {
                }
            }
            case "rtick" -> {
                rcount = n[7];
                rbox = rcount > 0 ? new int[]{n[1], n[2], n[3], n[4], n[5], n[6]} : null;
            }
            case "tick" -> {
                tick();
                entities = true;
            }
            case "nbt" -> {
                TileEntity te = level.getTileEntity(n[1], n[2], n[3]);
                if (te == null) {
                    if (print) {
                        out.append("=nbt none\n");
                    }
                    break;
                }
                String saved = nbt(te);
                CompoundTag tag = NbtIo.read(new DataInputStream(new ByteArrayInputStream(unhex(saved))));
                String again = nbt(TileEntity.loadStatic(tag));
                if (print) {
                    out.append("=nbt ").append(saved).append(' ').append(again).append('\n');
                }
            }
            case "explode" -> level.explode(null, Double.parseDouble(w[1]), Double.parseDouble(w[2]),
                Double.parseDouble(w[3]), Float.parseFloat(w[4]), n[5] != 0);
            case "explodeby" -> {
                Entity e = entity(n[1]);
                level.explode(e, e.x, e.y, e.z, Float.parseFloat(w[2]), n[3] != 0);
                e.remove();
            }
            case "mob" -> {
                Entity e = EntityIO.newEntity(w[1], level);
                e.moveTo(Double.parseDouble(w[2]), Double.parseDouble(w[3]), Double.parseDouble(w[4]),
                    Float.parseFloat(w[5]), 0.0F);
                level.addEntity(e);
            }
            case "player" -> {
                RefPlayer p = new RefPlayer(level);
                p.moveTo(Double.parseDouble(w[1]), Double.parseDouble(w[2]), Double.parseDouble(w[3]), 0.0F, 0.0F);
                level.addEntity(p);
            }
            case "fireball" -> level.addEntity(new Fireball(level, Double.parseDouble(w[1]), Double.parseDouble(w[2]),
                Double.parseDouble(w[3]), Double.parseDouble(w[4]), Double.parseDouble(w[5]), Double.parseDouble(w[6])));
            case "difficulty" -> level.difficulty = n[1];
            case "particles" -> particles = !particles;
            case "changes" -> changes = !changes;
            case "entities" -> {
                if (print) {
                    for (Entity e : level.entities) {
                        out.append("=m ").append(e.entityId).append(' ').append(className(e))
                            .append(' ').append(d(e.x)).append(' ').append(d(e.y)).append(' ').append(d(e.z))
                            .append(' ').append(d(e.xd)).append(' ').append(d(e.yd)).append(' ').append(d(e.zd))
                            .append(' ').append(f(e.yRot)).append(' ')
                            .append(e instanceof Mob m ? Integer.toString(m.health) : "-")
                            .append(' ').append(e.removed ? 1 : 0).append('\n');
                    }
                }
            }
            case "rand" -> {
                long v = level.random.nextLong();
                if (print) {
                    out.append("=r ").append(v).append('\n');
                }
            }
            case "portal" -> {
                Pig pig = new Pig(level);
                pig.moveTo(Double.parseDouble(w[1]), Double.parseDouble(w[2]), Double.parseDouble(w[3]),
                    Float.parseFloat(w[4]), 30.0F);
                pig.xd = 0.25;
                pig.yd = -0.5;
                pig.zd = 0.125;
                PortalForcer forcer = new PortalForcer();
                field(PortalForcer.class, "random").set(forcer, new Random(mix(0x50L << 40 ^ randomsCounter++)));
                forcer.force(level, pig);
                if (print) {
                    out.append("=t ").append(d(pig.x)).append(' ').append(d(pig.y)).append(' ').append(d(pig.z))
                        .append(' ').append(f(pig.yRot)).append(' ').append(f(pig.xRot)).append(' ').append(d(pig.xd))
                        .append(' ').append(d(pig.yd)).append(' ').append(d(pig.zd)).append('\n');
                }
            }
            default -> throw new IllegalArgumentException("command " + w[0]);
        }
        results(entities);
    }

    /** The script's lines with comments and blank lines gone, "ticks n" and "repeat n ... end" written out. */
    static List<String> expand(List<String> lines) {
        List<String> done = new ArrayList<>();
        for (int i = 0; i < lines.size(); i++) {
            String line = lines.get(i).strip();
            int hash = line.indexOf('#');
            if (hash >= 0) {
                line = line.substring(0, hash).strip();
            }
            if (line.isEmpty()) {
                continue;
            }
            String[] w = line.split("\\s+");
            if (w[0].equals("ticks")) {
                for (int t = Integer.parseInt(w[1]); t > 0; t--) {
                    done.add("tick");
                }
            } else if (w[0].equals("repeat")) {
                int depth = 1;
                int j = i + 1;
                for (; j < lines.size(); j++) {
                    String l = lines.get(j).strip();
                    if (l.startsWith("repeat")) {
                        depth++;
                    } else if (l.equals("end") && --depth == 0) {
                        break;
                    }
                }
                List<String> body = expand(lines.subList(i + 1, j));
                for (int r = Integer.parseInt(w[1]); r > 0; r--) {
                    done.addAll(body);
                }
                i = j;
            } else {
                done.add(String.join(" ", w));
            }
        }
        return done;
    }

    static void run(List<String> commands) throws Exception {
        for (String c : commands) {
            if (print) {
                out.append(c).append('\n');
            }
            exec(c.split(" "));
        }
    }

    public static void main(String[] args) throws Exception {
        // The game's classes print to System.out as they load (achievements, recipes): keep that out of the data.
        java.io.PrintStream stdout = System.out;
        System.setOut(System.err);
        if (args[0].equals("scenes")) {
            try (var files = Files.list(Path.of(args[1]))) {
                for (Path p : files.filter(f -> f.getFileName().toString().matches("[a-z].*\\.txt")
                        && !f.getFileName().toString().startsWith("bench")).sorted().toList()) {
                    run(expand(Files.readAllLines(p, StandardCharsets.UTF_8)));
                }
            } finally {
                stdout.write(out.toString().getBytes(StandardCharsets.UTF_8));
                stdout.flush();
            }
        } else if (args[0].equals("bench")) {
            List<String> commands = expand(Files.readAllLines(Path.of(args[1]), StandardCharsets.UTF_8));
            int runs = args.length > 2 ? Integer.parseInt(args[2]) : 5;
            print = false;
            for (int r = 0; r <= runs; r++) {
                long ticks = 0;
                long nanos = 0;
                for (String c : commands) {
                    long t0 = System.nanoTime();
                    exec(c.split(" "));
                    if (c.equals("tick")) {
                        nanos += System.nanoTime() - t0;
                        ticks++;
                    }
                }
                stdout.printf(java.util.Locale.ROOT, "%s run %d: %d ticks, %.3f ms, %.2f us/tick, blocks %08x%n",
                    r == 0 ? "warm-up" : "timed", r, ticks, nanos / 1e6, nanos / 1e3 / ticks, blockHash());
            }
        }
    }
}
