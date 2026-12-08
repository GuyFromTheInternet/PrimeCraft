import java.lang.reflect.Field;
import java.util.HashMap;
import java.util.Map;
import net.minecraft.client.Minecraft;
import net.minecraft.client.Options;
import net.minecraft.client.User;
import net.minecraft.client.multiplayer.ClientConnection;
import net.minecraft.client.multiplayer.MultiplayerLocalPlayer;
import net.minecraft.client.player.KeyboardInput;
import net.minecraft.network.packet.MovePlayerPacket;
import net.minecraft.network.packet.Packet;
import net.minecraft.network.packet.PlayerCommandPacket;
import net.minecraft.stats.Achievements;
import net.minecraft.stats.PlayerStats;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.chunk.LevelChunk;
import net.minecraft.world.level.tile.Tile;

/**
 * Prints reference data for pc-client's local player test (crates/client/tests/local_player_parity.rs): b1.7.3's
 * multiplayer local player, moved by its keyboard input with scripted key presses and mouse turns, on a small test
 * terrain, tick by tick, with every packet it sends.
 *
 * It needs EntityRef.java next to it (its headless level and its known random states) and the agent in agent/, as
 * EntityRef does (build the agent as agent/EntityRefAgent.java says):
 *
 *   JAVA="C:/Program Files/Java/jdk-25/bin/java.exe"
 *   CP="D:/Downoloads/MinecraftMod/minecraft/bin;target/entityref/agent.jar"
 *   "$JAVA" -javaagent:target/entityref/agent.jar -cp "$CP" tools/java-ref/LocalPlayerRef.java \
 *     | gzip -9n > crates/client/tests/data/local_player.txt.gz
 *
 * Keep this file ASCII. Floats are raw bits in hex; doubles are Java's shortest decimal, which reads back exactly.
 *
 * The player is MultiplayerLocalPlayer, as every client's is in the port. Its Minecraft is an empty shell: the player
 * reads only the statistics (the inventory achievement is taken, so no popup shows) and the options' key bindings.
 * Its connection records what is sent instead of sending it. The level is online and at difficulty 3, as a client's
 * is. Each scenario starts a fresh level and player with the randoms at known states.
 *
 * Lines:
 *   scenario NAME X Y Z YROT XROT   a fresh level, and the player moved to the feet's place and the turn
 *   key KEY 0|1                     the keyboard input's setKey with the options' binding for up, down, left,
 *                                   right, jump or sneak
 *   turn XO YO                      the mouse turns the player (Entity.turn)
 *   tick                            the level's tickEntities
 *   send move HASPOS HASROT X Y YVIEW Z YROT XROT ONGROUND   a MovePlayerPacket sent during that tick
 *   send cmd ACTION                 a PlayerCommandPacket sent during that tick
 *   p X Y Z XD YD ZD YROT XROT ONGROUND HCOLLISION FALL SLIDE WALKDIST BOB WASINWATER   the player after
 *                                   the tick
 */
public class LocalPlayerRef {
    static final StringBuilder out = new StringBuilder();

    /** The movement keys, by what they do; the data names them so, and each side presses its own binding. */
    enum Key {
        UP, DOWN, LEFT, RIGHT, JUMP, SNEAK
    }

    static final Key UP = Key.UP, DOWN = Key.DOWN, LEFT = Key.LEFT, RIGHT = Key.RIGHT, JUMP = Key.JUMP,
            SNEAK = Key.SNEAK;

    static String f(float v) {
        return Integer.toHexString(Float.floatToRawIntBits(v));
    }

    static String d(double v) {
        return Double.toString(v);
    }

    static String b(boolean v) {
        return v ? "1" : "0";
    }

    // ---- Terrain -------------------------------------------------------------------------------------------------

    static final int STONE = 1, GRASS = 2, CALM_WATER = 9, SLAB = 44, LADDER = 65;

    /** The test terrain's block at a place; local_player_parity.rs's `block` is the same. */
    static int block(int x, int y, int z) {
        // A pool four deep.
        if (x >= 8 && x <= 13 && z >= -3 && z <= 3 && y >= 60 && y <= 63) {
            return CALM_WATER;
        }
        if (y < 63) {
            return STONE;
        }
        if (y == 63) {
            return GRASS;
        }
        // A wall three high, too high to jump.
        if (x == 5 && z >= -3 && z <= 3 && y <= 66) {
            return STONE;
        }
        // A tower four high, flat on top, for sneaking at its edges.
        if (x >= -6 && x <= -3 && z >= -2 && z <= 2 && y <= 67) {
            return STONE;
        }
        // A step one high, and slabs beside it.
        if (z == -6 && x >= -1 && x <= 1 && y == 64) {
            return STONE;
        }
        if (z == -6 && x >= 2 && x <= 3 && y == 64) {
            return SLAB;
        }
        // A column with a ladder on its east face.
        if (x == -2 && z == 8 && y <= 71) {
            return STONE;
        }
        if (x == -1 && z == 8 && y <= 71) {
            return LADDER;
        }
        // A pillar twelve high.
        if (x >= 0 && x <= 1 && z >= 12 && z <= 13 && y <= 75) {
            return STONE;
        }
        return 0;
    }

    /** The ladder hangs on the block to its west (data 5). */
    static int data(int x, int y, int z) {
        return block(x, y, z) == LADDER ? 5 : 0;
    }

    static EntityRef.RefLevel buildLevel() {
        EntityRef.RefLevel level = EntityRef.newLevel(42L);
        for (int cx = -3; cx <= 3; cx++) {
            for (int cz = -3; cz <= 3; cz++) {
                byte[] blocks = new byte[32768];
                for (int x = 0; x < 16; x++) {
                    for (int z = 0; z < 16; z++) {
                        for (int y = 0; y < 128; y++) {
                            blocks[x << 11 | z << 7 | y] = (byte) block(cx * 16 + x, y, cz * 16 + z);
                        }
                    }
                }
                LevelChunk c = new LevelChunk(level, blocks, cx, cz);
                for (int x = 0; x < 16; x++) {
                    for (int z = 0; z < 16; z++) {
                        for (int y = 0; y < 128; y++) {
                            int data = data(cx * 16 + x, y, cz * 16 + z);
                            if (data != 0) {
                                c.setData(x, y, z, data);
                            }
                        }
                    }
                }
                level.put(c);
                c.recalcHeightmap();
            }
        }
        level.isOnline = true;
        level.difficulty = 3;
        level.random.setSeed(4242L);
        return level;
    }

    // ---- The player --------------------------------------------------------------------------------------------------

    /** A connection that writes down what the player sends. Made without its constructor, which opens a socket. */
    static class RecordingConnection extends ClientConnection {
        RecordingConnection() throws Exception {
            super(null, null, 0);
        }

        public void send(Packet packet) {
            if (packet instanceof MovePlayerPacket p) {
                out.append("send move ").append(b(p.hasPos)).append(' ').append(b(p.hasRot)).append(' ')
                        .append(d(p.x)).append(' ').append(d(p.y)).append(' ').append(d(p.yView)).append(' ')
                        .append(d(p.z)).append(' ').append(f(p.yRot)).append(' ').append(f(p.xRot)).append(' ')
                        .append(b(p.onGround)).append('\n');
            } else if (packet instanceof PlayerCommandPacket p) {
                out.append("send cmd ").append(p.action).append('\n');
            } else {
                out.append("send ").append(packet.getClass().getSimpleName()).append('\n');
            }
        }
    }

    static sun.misc.Unsafe unsafe() throws Exception {
        Field f = sun.misc.Unsafe.class.getDeclaredField("theUnsafe");
        f.setAccessible(true);
        return (sun.misc.Unsafe) f.get(null);
    }

    static void set(Object o, Class<?> c, String name, Object value) throws Exception {
        Field f = c.getDeclaredField(name);
        f.setAccessible(true);
        f.set(o, value);
    }

    /** Minecraft is abstract; this one is made without its constructor, which opens a window. */
    static class RefMinecraft extends Minecraft {
        RefMinecraft() {
            super(0, 0, false);
        }

        public void onCrash(net.minecraft.client.CrashReport report) {
        }
    }

    /** An empty Minecraft with what the local player reads: the statistics and the options' key bindings. */
    static Minecraft minecraft;
    static Options options;

    static void makeMinecraft() throws Exception {
        sun.misc.Unsafe u = unsafe();
        minecraft = (Minecraft) u.allocateInstance(RefMinecraft.class);
        PlayerStats stats = (PlayerStats) u.allocateInstance(PlayerStats.class);
        Map<Object, Integer> totals = new HashMap<>();
        totals.put(Achievements.openInventory, 1);
        set(stats, PlayerStats.class, "totals", totals);
        set(stats, PlayerStats.class, "unsent", new HashMap<>());
        minecraft.stats = stats;
        options = new Options();
        minecraft.options = options;
    }

    static EntityRef.RefLevel level;
    static MultiplayerLocalPlayer player;
    static KeyboardInput input;

    static void scenario(String name, double x, double y, double z, float yRot, float xRot) throws Exception {
        level = buildLevel();
        EntityRef.resetRandoms();
        ClientConnection connection = (ClientConnection) unsafe().allocateInstance(RecordingConnection.class);
        player = new MultiplayerLocalPlayer(minecraft, level, new User("ref", "-"), connection);
        player.moveTo(x, y, z, yRot, xRot);
        input = new KeyboardInput(options);
        player.input = input;
        level.addEntity(player);
        out.append("scenario ").append(name).append(' ').append(d(x)).append(' ').append(d(y)).append(' ')
                .append(d(z)).append(' ').append(f(yRot)).append(' ').append(f(xRot)).append('\n');
    }

    static void key(Key key, boolean down) {
        out.append("key ").append(key.name().toLowerCase()).append(' ').append(b(down)).append('\n');
        int code = switch (key) {
            case UP -> options.keyUp.key;
            case DOWN -> options.keyDown.key;
            case LEFT -> options.keyLeft.key;
            case RIGHT -> options.keyRight.key;
            case JUMP -> options.keyJump.key;
            case SNEAK -> options.keySneak.key;
        };
        input.setKey(code, down);
    }

    static void turn(float xo, float yo) {
        out.append("turn ").append(f(xo)).append(' ').append(f(yo)).append('\n');
        player.turn(xo, yo);
    }

    /** An entity field the player keeps to itself. */
    static Object field(MultiplayerLocalPlayer p, String name) {
        try {
            Field f = net.minecraft.world.entity.Entity.class.getDeclaredField(name);
            f.setAccessible(true);
            return f.get(p);
        } catch (ReflectiveOperationException e) {
            throw new RuntimeException(e);
        }
    }

    static void ticks(int n) {
        for (int i = 0; i < n; i++) {
            out.append("tick\n");
            level.tickEntities();
            MultiplayerLocalPlayer p = player;
            out.append("p ").append(d(p.x)).append(' ').append(d(p.y)).append(' ').append(d(p.z)).append(' ')
                    .append(d(p.xd)).append(' ').append(d(p.yd)).append(' ').append(d(p.zd)).append(' ')
                    .append(f(p.yRot)).append(' ').append(f(p.xRot)).append(' ').append(b(p.onGround)).append(' ')
                    .append(b(p.horizontalCollision)).append(' ').append(f((Float) field(p, "fallDistance"))).append(' ')
                    .append(f(p.ySlideOffset)).append(' ').append(f(p.walkDist)).append(' ').append(f(p.bob))
                    .append(' ').append(b((Boolean) field(p, "wasInWater"))).append('\n');
        }
    }

    // ---- Scenarios ----------------------------------------------------------------------------------------------------

    /** Walks east into the wall, jumps against it, slides along it at an angle, strafes, and stops. */
    static void wall() throws Exception {
        scenario("wall", 0.5, 64.0, 0.5, -90.0F, 0.0F);
        ticks(5);
        key(UP, true);
        ticks(50);
        key(JUMP, true);
        ticks(20);
        key(JUMP, false);
        turn(300.0F, 0.0F);
        ticks(30);
        key(UP, false);
        key(LEFT, true);
        ticks(20);
        key(LEFT, false);
        key(RIGHT, true);
        key(DOWN, true);
        ticks(15);
        key(RIGHT, false);
        key(DOWN, false);
        ticks(20);
    }

    /** Walks south into a step one high, jumps onto it and off the far side. */
    static void jump() throws Exception {
        scenario("jump", 0.5, 64.0, -2.5, 180.0F, 0.0F);
        key(UP, true);
        ticks(25);
        key(JUMP, true);
        ticks(30);
        key(JUMP, false);
        ticks(10);
        key(UP, false);
        ticks(15);
        key(JUMP, true);
        ticks(12);
        key(JUMP, false);
        ticks(10);
    }

    /** Walks south onto the slabs, which it steps up without jumping, and off them. */
    static void slab() throws Exception {
        scenario("slab", 2.5, 64.0, -3.5, 180.0F, 10.0F);
        key(UP, true);
        ticks(40);
        key(UP, false);
        ticks(10);
    }

    /** Sneaks to the tower's edges, straight and at an angle, then walks off and falls. */
    static void sneak() throws Exception {
        scenario("sneak", -4.5, 68.0, 0.5, 90.0F, 0.0F);
        key(SNEAK, true);
        ticks(3);
        key(UP, true);
        ticks(60);
        turn(-300.0F, 20.0F);
        ticks(30);
        turn(-300.0F, 0.0F);
        ticks(40);
        key(UP, false);
        key(LEFT, true);
        ticks(40);
        key(LEFT, false);
        key(UP, true);
        key(SNEAK, false);
        ticks(40);
        key(UP, false);
        ticks(10);
    }

    /** Walks into the pool and sinks, swims up with the jump key, crosses it and climbs out over the edge. */
    static void swim() throws Exception {
        scenario("swim", 6.5, 64.0, 0.5, -90.0F, 0.0F);
        key(UP, true);
        ticks(40);
        key(UP, false);
        ticks(30);
        key(JUMP, true);
        ticks(20);
        key(UP, true);
        ticks(70);
        key(UP, false);
        key(JUMP, false);
        ticks(20);
        key(SNEAK, true);
        ticks(10);
        key(SNEAK, false);
        ticks(10);
    }

    /** Walks west into the ladder and climbs it, holds on sneaking, slides down, climbs again and steps off the top. */
    static void ladder() throws Exception {
        scenario("ladder", 1.5, 64.0, 8.5, 90.0F, 0.0F);
        key(UP, true);
        ticks(45);
        key(UP, false);
        ticks(8);
        key(SNEAK, true);
        ticks(20);
        key(SNEAK, false);
        ticks(25);
        key(UP, true);
        ticks(90);
        key(JUMP, true);
        ticks(15);
        key(JUMP, false);
        ticks(30);
        key(UP, false);
        ticks(10);
    }

    /** Walks off the pillar's top and falls twelve blocks. */
    static void fall() throws Exception {
        scenario("fall", 1.0, 76.0, 13.0, 0.0F, 45.0F);
        key(UP, true);
        ticks(15);
        key(UP, false);
        ticks(50);
    }

    /** Stands and looks round with the mouse, sneaking now and then: the turns and commands it sends. */
    static void look() throws Exception {
        scenario("look", 0.5, 64.0, 2.5, 0.0F, 0.0F);
        ticks(3);
        for (int i = 0; i < 40; i++) {
            turn(i * 7.3F - 100.0F, (i % 7) * 3.1F - 9.0F);
            if (i % 9 == 4) {
                key(SNEAK, i % 2 == 0);
            }
            ticks(1);
        }
        key(SNEAK, false);
        ticks(30);
    }

    public static void main(String[] args) throws Exception {
        java.io.PrintStream stdout = System.out;
        System.setOut(new java.io.PrintStream(java.io.OutputStream.nullOutputStream()));
        Tile.tiles[1].getClass();
        Item.items[256].getClass();
        System.setOut(stdout);
        makeMinecraft();
        out.append("# b1.7.3's MultiplayerLocalPlayer with scripted keys; made by tools/java-ref/LocalPlayerRef.java,\n");
        out.append("# which says how to make it again.\n");
        wall();
        jump();
        slab();
        sneak();
        swim();
        ladder();
        fall();
        look();
        System.out.print(out);
    }
}
