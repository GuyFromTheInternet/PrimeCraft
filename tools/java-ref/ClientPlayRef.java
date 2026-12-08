import java.lang.reflect.Field;
import java.util.ArrayList;
import java.util.List;
import net.minecraft.client.Minecraft;
import net.minecraft.client.Options;
import net.minecraft.client.User;
import net.minecraft.client.gui.Screen;
import net.minecraft.client.multiplayer.ClientConnection;
import net.minecraft.client.multiplayer.MultiPlayerGameMode;
import net.minecraft.client.multiplayer.MultiPlayerLevel;
import net.minecraft.client.multiplayer.ReceivingLevelScreen;
import net.minecraft.client.player.KeyboardInput;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.network.Connection;
import net.minecraft.network.packet.AddEntityPacket;
import net.minecraft.network.packet.AddItemEntityPacket;
import net.minecraft.network.packet.AddMobPacket;
import net.minecraft.network.packet.AddPlayerPacket;
import net.minecraft.network.packet.AnimatePacket;
import net.minecraft.network.packet.BlockRegionUpdatePacket;
import net.minecraft.network.packet.ChunkTilesUpdatePacket;
import net.minecraft.network.packet.ChunkVisibilityPacket;
import net.minecraft.network.packet.EntityEventPacket;
import net.minecraft.network.packet.MoveEntityPacket;
import net.minecraft.network.packet.MovePlayerPacket;
import net.minecraft.network.packet.Packet;
import net.minecraft.network.packet.RemoveEntityPacket;
import net.minecraft.network.packet.SetEntityMotionPacket;
import net.minecraft.network.packet.SetEquippedItemPacket;
import net.minecraft.network.packet.SetHealthPacket;
import net.minecraft.network.packet.SetSpawnPositionPacket;
import net.minecraft.network.packet.SetTimePacket;
import net.minecraft.network.packet.TeleportEntityPacket;
import net.minecraft.network.packet.TileUpdatePacket;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.tile.Tile;

/**
 * Prints reference data for pc-client's scripted-server test (crates/client/tests/client_play.rs): b1.7.3's own
 * ClientConnection handlers, on a MultiPlayerLevel, fed a script of packets from a pretend server, ticked as
 * Minecraft.tick ticked a multiplayer client. After each tick, every entity in the level and the local player's
 * health, as the handlers and the entity ticks left them; and every packet the client sent.
 *
 * It needs LocalPlayerRef.java and EntityRef.java next to it, and the agent in agent/ (build it as
 * agent/EntityRefAgent.java says):
 *
 *   JAVA="C:/Program Files/Java/jdk-25/bin/java.exe"
 *   CP="D:/Downoloads/MinecraftMod/minecraft/bin;target/entityref/agent.jar"
 *   "$JAVA" -javaagent:target/entityref/agent.jar -cp "$CP" tools/java-ref/ClientPlayRef.java \
 *     | gzip -9n > crates/client/tests/data/client_play.txt.gz
 *
 * Keep this file ASCII. Floats are raw bits in hex; doubles are Java's shortest decimal, which reads back exactly.
 *
 * The pretend server speaks b1.7.3's packets: places in 32nds of a block, turns in 256ths of a circle, motion in
 * 8000ths (an item's in 128ths). The data writes each packet's numbers as b1.7.3 had them; the Rust test turns them
 * into the port's packets as a server would. The client's Minecraft is an empty shell with what these handlers and
 * the local player read; its network connection writes down what is sent. The login runs handleLogin's statements
 * and Minecraft.setLevel's multiplayer ones without the renderer, the sounds and the statistics.
 *
 * Lines:
 *   login ID SEED TIME SX SY SZ        the server's login, then its spawn point and time (one packet in the port)
 *   pk KIND ...                        a packet the server sends; read at the client's next tick
 *   tick                               one client tick
 *   sent move HASPOS HASROT X Y YVIEW Z YROT XROT ONGROUND   a packet the client sent in that tick
 *   e ID X Y Z XD YD ZD YROT XROT ONGROUND REMOVED XP YP ZP   each entity in the level's list after the tick
 *   pl HEALTH HURTTIME INVULNERABLETIME   the local player after the tick
 *   time T                             the level's time after the tick
 *   tile X Y Z ID DATA                 a block at the end
 */
public class ClientPlayRef {
    static final StringBuilder out = new StringBuilder();

    static String f(float v) {
        return LocalPlayerRef.f(v);
    }

    static String d(double v) {
        return LocalPlayerRef.d(v);
    }

    static String b(boolean v) {
        return LocalPlayerRef.b(v);
    }

    // ---- The client's shell ------------------------------------------------------------------------------------------

    /** Minecraft is abstract; this one is made without its constructor, and only keeps the screen it is given. */
    static class RefMinecraft extends Minecraft {
        RefMinecraft() {
            super(0, 0, false);
        }

        public void onCrash(net.minecraft.client.CrashReport report) {
        }

        public void setScreen(Screen screen) {
            this.screen = screen;
        }
    }

    /** The network under the client: it writes down what is sent. Made without its constructor. */
    static class RecordingNet extends Connection {
        RecordingNet() throws Exception {
            super(null, null, null);
        }

        public void send(Packet packet) {
            if (packet instanceof MovePlayerPacket p) {
                out.append("sent move ").append(b(p.hasPos)).append(' ').append(b(p.hasRot)).append(' ')
                        .append(d(p.x)).append(' ').append(d(p.y)).append(' ').append(d(p.yView)).append(' ')
                        .append(d(p.z)).append(' ').append(f(p.yRot)).append(' ').append(f(p.xRot)).append(' ')
                        .append(b(p.onGround)).append('\n');
            } else {
                out.append("sent ").append(packet.getClass().getSimpleName()).append('\n');
            }
        }
    }

    /** The client connection, its packets coming from the script: at most 101 a tick, as Connection.tick read. */
    static class ScriptedConnection extends ClientConnection {
        List<Object> queue;

        ScriptedConnection() throws Exception {
            super(null, null, 0);
        }

        public void tick() {
            for (int n = 0; n < 101 && !this.queue.isEmpty(); n++) {
                Object o = this.queue.remove(0);
                if (o instanceof Runnable r) {
                    r.run();
                } else {
                    ((Packet) o).handle(this);
                }
            }
        }
    }

    static Object get(Object o, Class<?> c, String name) throws Exception {
        Field f = c.getDeclaredField(name);
        f.setAccessible(true);
        return f.get(o);
    }

    static RefMinecraft minecraft;
    static ScriptedConnection connection;
    static MultiPlayerLevel level;
    static int recheckPlayerIn;

    static void makeClient() throws Exception {
        sun.misc.Unsafe u = LocalPlayerRef.unsafe();
        LocalPlayerRef.makeMinecraft();
        minecraft = (RefMinecraft) u.allocateInstance(RefMinecraft.class);
        minecraft.stats = LocalPlayerRef.minecraft.stats;
        minecraft.options = new Options();
        minecraft.user = new User("tester", "-");
        connection = (ScriptedConnection) u.allocateInstance(ScriptedConnection.class);
        connection.queue = new ArrayList<>();
        LocalPlayerRef.set(connection, ClientConnection.class, "minecraft", minecraft);
        LocalPlayerRef.set(connection, ClientConnection.class, "connection", u.allocateInstance(RecordingNet.class));
    }

    /** handleLogin, then Minecraft.setLevel's multiplayer statements; the statistics and the renderer left out. */
    static void login(int id, long seed) {
        try {
            minecraft.gameMode = new MultiPlayerGameMode(minecraft, connection);
            level = new MultiPlayerLevel(connection, seed, 0);
            level.isOnline = true;
            LocalPlayerRef.set(connection, ClientConnection.class, "level", level);
            minecraft.level = level;
            minecraft.gameMode.initLevel(level);
            minecraft.player = (LocalPlayer) minecraft.gameMode.createPlayer(level);
            minecraft.player.resetPos();
            minecraft.gameMode.initPlayer(minecraft.player);
            minecraft.player.input = new KeyboardInput(minecraft.options);
            minecraft.gameMode.adjustPlayer(minecraft.player);
            level.loadPlayer(minecraft.player);
            minecraft.player.dimension = 0;
            minecraft.setScreen((Screen) LocalPlayerRef.unsafe().allocateInstance(ReceivingLevelScreen.class));
            minecraft.player.entityId = id;
        } catch (Exception e) {
            throw new RuntimeException(e);
        }
    }

    /** Minecraft.tick's multiplayer level half: the open screen reads the connection, then the level ticks. */
    static void tick() throws Exception {
        out.append("tick\n");
        if (level == null || minecraft.screen != null) {
            connection.tick();
        }
        if (level != null) {
            if (minecraft.player != null && ++recheckPlayerIn == 30) {
                recheckPlayerIn = 0;
                level.ensureAdded(minecraft.player);
            }
            level.difficulty = 3;
            if (level.lightningFlash > 0) {
                level.lightningFlash--;
            }
            level.tickEntities();
            level.tick();
        }
        state();
    }

    static void state() throws Exception {
        if (level == null) {
            return;
        }
        out.append("time ").append(level.getTime()).append('\n');
        for (Entity e : level.entities) {
            out.append("e ").append(e.entityId).append(' ').append(d(e.x)).append(' ').append(d(e.y)).append(' ')
                    .append(d(e.z)).append(' ').append(d(e.xd)).append(' ').append(d(e.yd)).append(' ').append(d(e.zd))
                    .append(' ').append(f(e.yRot)).append(' ').append(f(e.xRot)).append(' ').append(b(e.onGround))
                    .append(' ').append(b(e.removed)).append(' ').append(e.xp).append(' ').append(e.yp).append(' ')
                    .append(e.zp).append('\n');
        }
        LocalPlayer p = minecraft.player;
        out.append("pl ").append(p.health).append(' ').append(p.hurtTime).append(' ').append(p.invulnerableTime)
                .append('\n');
    }

    static void ticks(int n) throws Exception {
        for (int i = 0; i < n; i++) {
            tick();
        }
    }

    // ---- The pretend server ------------------------------------------------------------------------------------------

    static void send(String line, Object packet) {
        out.append("pk ").append(line).append('\n');
        connection.queue.add(packet);
    }

    static void sendLogin(int id, long seed, long time, int sx, int sy, int sz) {
        out.append("login ").append(id).append(' ').append(seed).append(' ').append(time).append(' ').append(sx)
                .append(' ').append(sy).append(' ').append(sz).append('\n');
        connection.queue.add((Runnable) () -> {
            login(id, seed);
            SetSpawnPositionPacket spawn = new SetSpawnPositionPacket();
            spawn.x = sx;
            spawn.y = sy;
            spawn.z = sz;
            connection.handleSetSpawn(spawn);
            SetTimePacket t = new SetTimePacket();
            t.time = time;
            connection.handleSetTime(t);
        });
    }

    /** A chunk of LocalPlayerRef's terrain: the chunk made visible, then all of it as one region, unlit. */
    static void sendChunk(int cx, int cz) {
        ChunkVisibilityPacket v = new ChunkVisibilityPacket();
        v.x = cx;
        v.z = cz;
        v.visible = true;
        send("visible " + cx + " " + cz, v);
        byte[] buffer = new byte[32768 * 5 / 2];
        for (int x = 0; x < 16; x++) {
            for (int z = 0; z < 16; z++) {
                for (int y = 0; y < 128; y++) {
                    int i = x << 11 | z << 7 | y;
                    buffer[i] = (byte) LocalPlayerRef.block(cx * 16 + x, y, cz * 16 + z);
                    int data = LocalPlayerRef.data(cx * 16 + x, y, cz * 16 + z);
                    buffer[32768 + (i >> 1)] |= (byte) ((i & 1) == 0 ? data : data << 4);
                }
            }
        }
        BlockRegionUpdatePacket r = new BlockRegionUpdatePacket();
        r.x = cx * 16;
        r.y = 0;
        r.z = cz * 16;
        r.xs = 16;
        r.ys = 128;
        r.zs = 16;
        r.buffer = buffer;
        send("chunk " + cx + " " + cz, r);
    }

    static void sendRegion(int x, int y, int z, int xs, int ys, int zs, int tile) {
        int n = xs * ys * zs;
        byte[] buffer = new byte[n * 5 / 2];
        for (int i = 0; i < n; i++) {
            buffer[i] = (byte) tile;
        }
        BlockRegionUpdatePacket r = new BlockRegionUpdatePacket();
        r.x = x;
        r.y = y;
        r.z = z;
        r.xs = xs;
        r.ys = ys;
        r.zs = zs;
        r.buffer = buffer;
        send("region " + x + " " + y + " " + z + " " + xs + " " + ys + " " + zs + " " + tile, r);
    }

    static void sendTile(int x, int y, int z, int tile, int data) {
        TileUpdatePacket p = new TileUpdatePacket();
        p.x = x;
        p.y = y;
        p.z = z;
        p.block = tile;
        p.data = data;
        send("tile " + x + " " + y + " " + z + " " + tile + " " + data, p);
    }

    /** Blocks in one chunk, each as "x,y,z,tile,data" with x and z in the chunk. */
    static void sendTiles(int xc, int zc, int[][] changes) {
        ChunkTilesUpdatePacket p = new ChunkTilesUpdatePacket();
        p.xc = xc;
        p.zc = zc;
        p.count = changes.length;
        p.positions = new short[changes.length];
        p.blocks = new byte[changes.length];
        p.data = new byte[changes.length];
        StringBuilder line = new StringBuilder("tiles " + xc + " " + zc);
        for (int i = 0; i < changes.length; i++) {
            int[] c = changes[i];
            p.positions[i] = (short) (c[0] << 12 | c[2] << 8 | c[1]);
            p.blocks[i] = (byte) c[3];
            p.data[i] = (byte) c[4];
            line.append(' ').append(c[0]).append(',').append(c[1]).append(',').append(c[2]).append(',').append(c[3])
                    .append(',').append(c[4]);
        }
        send(line.toString(), p);
    }

    static void sendMovePlayer(double x, double y, double yView, double z, float yRot, float xRot) {
        MovePlayerPacket p = new MovePlayerPacket();
        p.x = x;
        p.y = y;
        p.yView = yView;
        p.z = z;
        p.yRot = yRot;
        p.xRot = xRot;
        p.hasPos = true;
        p.hasRot = true;
        send("moveplayer " + d(x) + " " + d(y) + " " + d(yView) + " " + d(z) + " " + f(yRot) + " " + f(xRot), p);
    }

    static void sendAddPlayer(int id, String name, int x, int y, int z, int yRot, int xRot, int item) {
        AddPlayerPacket p = new AddPlayerPacket();
        p.id = id;
        p.name = name;
        p.x = x;
        p.y = y;
        p.z = z;
        p.yRot = (byte) yRot;
        p.xRot = (byte) xRot;
        p.carriedItem = item;
        send("addplayer " + id + " " + name + " " + x + " " + y + " " + z + " " + yRot + " " + xRot + " " + item, p);
    }

    static void sendAddMob(int id, int type, int x, int y, int z, int yRot, int xRot) {
        AddMobPacket p = new AddMobPacket();
        p.id = id;
        p.type = (byte) type;
        p.x = x;
        p.y = y;
        p.z = z;
        p.yRot = (byte) yRot;
        p.xRot = (byte) xRot;
        send("addmob " + id + " " + type + " " + x + " " + y + " " + z + " " + yRot + " " + xRot, p);
    }

    static void sendAddItem(int id, int x, int y, int z, int xa, int ya, int za, int item, int count, int aux) {
        AddItemEntityPacket p = new AddItemEntityPacket();
        p.id = id;
        p.x = x;
        p.y = y;
        p.z = z;
        p.xa = (byte) xa;
        p.ya = (byte) ya;
        p.za = (byte) za;
        p.itemId = item;
        p.itemCount = count;
        p.auxValue = aux;
        send("additem " + id + " " + x + " " + y + " " + z + " " + xa + " " + ya + " " + za + " " + item + " " + count
                + " " + aux, p);
    }

    static void sendAddEntity(int id, int type, int x, int y, int z, int data, int xa, int ya, int za) {
        AddEntityPacket p = new AddEntityPacket();
        p.id = id;
        p.type = type;
        p.x = x;
        p.y = y;
        p.z = z;
        p.data = data;
        p.xa = xa;
        p.ya = ya;
        p.za = za;
        send("addentity " + id + " " + type + " " + x + " " + y + " " + z + " " + data + " " + xa + " " + ya + " " + za,
                p);
    }

    static void sendMove(int id, int xa, int ya, int za) {
        MoveEntityPacket p = new MoveEntityPacket();
        p.id = id;
        p.xa = (byte) xa;
        p.ya = (byte) ya;
        p.za = (byte) za;
        send("move " + id + " " + xa + " " + ya + " " + za, p);
    }

    static void sendMoveRot(int id, int xa, int ya, int za, int yRot, int xRot) {
        MoveEntityPacket p = new MoveEntityPacket();
        p.id = id;
        p.xa = (byte) xa;
        p.ya = (byte) ya;
        p.za = (byte) za;
        p.yRot = (byte) yRot;
        p.xRot = (byte) xRot;
        p.hasRot = true;
        send("moverot " + id + " " + xa + " " + ya + " " + za + " " + yRot + " " + xRot, p);
    }

    static void sendTeleport(int id, int x, int y, int z, int yRot, int xRot) {
        TeleportEntityPacket p = new TeleportEntityPacket();
        p.id = id;
        p.x = x;
        p.y = y;
        p.z = z;
        p.yRot = (byte) yRot;
        p.xRot = (byte) xRot;
        send("teleport " + id + " " + x + " " + y + " " + z + " " + yRot + " " + xRot, p);
    }

    static void sendMotion(int id, int xa, int ya, int za) {
        SetEntityMotionPacket p = new SetEntityMotionPacket();
        p.id = id;
        p.xa = xa;
        p.ya = ya;
        p.za = za;
        send("motion " + id + " " + xa + " " + ya + " " + za, p);
    }

    static void sendRemove(int id) {
        RemoveEntityPacket p = new RemoveEntityPacket();
        p.id = id;
        send("remove " + id, p);
    }

    static void sendTime(long time) {
        SetTimePacket p = new SetTimePacket();
        p.time = time;
        send("time " + time, p);
    }

    static void sendHealth(int health) {
        SetHealthPacket p = new SetHealthPacket();
        p.health = health;
        send("health " + health, p);
    }

    static void sendEvent(int id, int event) {
        EntityEventPacket p = new EntityEventPacket();
        p.entityId = id;
        p.eventId = (byte) event;
        send("event " + id + " " + event, p);
    }

    static void sendAnimate(int id, int action) {
        AnimatePacket p = new AnimatePacket();
        p.id = id;
        p.action = action;
        send("animate " + id + " " + action, p);
    }

    static void sendEquip(int id, int slot, int item, int aux) {
        SetEquippedItemPacket p = new SetEquippedItemPacket();
        p.entity = id;
        p.slot = slot;
        p.item = item;
        p.auxValue = aux;
        send("equip " + id + " " + slot + " " + item + " " + aux, p);
    }

    static void tileLine(int x, int y, int z) {
        out.append("tile ").append(x).append(' ').append(y).append(' ').append(z).append(' ')
                .append(level.getTile(x, y, z)).append(' ').append(level.getData(x, y, z)).append('\n');
    }

    // ---- The script ----------------------------------------------------------------------------------------------------

    static final int PLAYER = 1234, OTHER = 500, PIG = 501, ITEM = 502, BOAT = 503;

    static void script() throws Exception {
        // The login and the world round the spawn, in one batch: the client reads them in its first tick.
        sendLogin(PLAYER, 42L, 6000L, 8, 64, 8);
        for (int cx = -3; cx <= 3; cx++) {
            for (int cz = -3; cz <= 3; cz++) {
                sendChunk(cx, cz);
            }
        }
        ticks(1);
        // The player falls until the server puts it down; then the waiting screen closes.
        ticks(2);
        sendMovePlayer(8.5, 64.0 + 1.62F, 64.0, 8.5, 90.0F, 0.0F);
        ticks(2);

        // Others: a player with a sword, a pig, an item thrown up, and a boat pushed off.
        sendAddPlayer(OTHER, "Other", 400, 2048, 144, 64, 0, 267);
        sendAddMob(PIG, 90, 464, 2048, 272, 32, 0);
        sendAddItem(ITEM, 336, 2112, 336, 10, 20, -5, 1, 3, 0);
        sendAddEntity(BOAT, 1, 528, 2048, 80, 1, 800, 0, 400);
        ticks(2);

        for (int t = 0; t < 30; t++) {
            if (t % 3 == 0) {
                sendMoveRot(OTHER, 4, 0, 3, 64 + t, -t);
            } else {
                sendMove(OTHER, 4, t == 7 ? 16 : 0, 3);
            }
            if (t % 2 == 0) {
                sendMoveRot(PIG, -3, 0, 2, 32 - 2 * t, 0);
            }
            if (t % 4 == 1) {
                sendMove(BOAT, 6, 0, 2);
            }
            switch (t) {
                case 3 -> sendTile(9, 64, 9, 1, 0);
                case 5 -> sendTiles(0, 0, new int[][] {{1, 64, 1, 4, 0}, {2, 64, 1, 4, 0}, {3, 65, 1, 20, 0},
                        {15, 64, 15, 44, 2}});
                case 6 -> sendRegion(4, 64, 12, 2, 2, 2, 20);
                case 8 -> sendMotion(ITEM, 1200, 2400, -800);
                case 10 -> sendEquip(OTHER, 0, 1, 0);
                case 11 -> sendAnimate(OTHER, 1);
                case 12 -> sendEvent(PIG, 2);
                case 14 -> sendTeleport(PIG, 480, 2080, 300, 100, 10);
                case 16 -> sendTime(7000L);
                case 17 -> sendHealth(20);
                case 18 -> sendHealth(15);
                case 21 -> sendHealth(18);
                case 24 -> sendRemove(ITEM);
                case 26 -> sendTeleport(OTHER, 320, 2048, 320, 0, 0);
                default -> {
                }
            }
            ticks(1);
        }
        ticks(12);
        tileLine(9, 64, 9);
        tileLine(1, 64, 1);
        tileLine(2, 64, 1);
        tileLine(3, 65, 1);
        tileLine(15, 64, 15);
        tileLine(4, 64, 12);
        tileLine(5, 65, 13);
        tileLine(6, 64, 12);
        tileLine(-1, 70, 8);
    }

    public static void main(String[] args) throws Exception {
        java.io.PrintStream stdout = System.out;
        System.setOut(new java.io.PrintStream(java.io.OutputStream.nullOutputStream()));
        Tile.tiles[1].getClass();
        Item.items[256].getClass();
        System.setOut(stdout);
        makeClient();
        EntityRef.resetRandoms();
        out.append("# b1.7.3's ClientConnection fed a scripted server; made by tools/java-ref/ClientPlayRef.java,\n");
        out.append("# which says how to make it again.\n");
        script();
        System.out.print(out);
    }
}
