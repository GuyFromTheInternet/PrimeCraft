import com.mojang.nbt.CompoundTag;
import java.lang.reflect.Field;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import net.minecraft.client.Minecraft;
import net.minecraft.client.Options;
import net.minecraft.client.User;
import net.minecraft.client.gui.Screen;
import net.minecraft.client.multiplayer.ClientConnection;
import net.minecraft.client.multiplayer.MultiPlayerGameMode;
import net.minecraft.client.multiplayer.MultiPlayerLevel;
import net.minecraft.client.multiplayer.MultiplayerLocalPlayer;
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
import net.minecraft.network.packet.ContainerAckPacket;
import net.minecraft.network.packet.ContainerClickPacket;
import net.minecraft.network.packet.ContainerClosePacket;
import net.minecraft.network.packet.ContainerOpenPacket;
import net.minecraft.network.packet.ContainerSetContentPacket;
import net.minecraft.network.packet.ContainerSetDataPacket;
import net.minecraft.network.packet.ContainerSetSlotPacket;
import net.minecraft.network.packet.EntityEventPacket;
import net.minecraft.network.packet.ItemDataPacket;
import net.minecraft.network.packet.MoveEntityPacket;
import net.minecraft.network.packet.MovePlayerPacket;
import net.minecraft.network.packet.Packet;
import net.minecraft.network.packet.RemoveEntityPacket;
import net.minecraft.network.packet.SetEntityMotionPacket;
import net.minecraft.network.packet.SetEquippedItemPacket;
import net.minecraft.network.packet.SetHealthPacket;
import net.minecraft.network.packet.SetSpawnPositionPacket;
import net.minecraft.network.packet.SetTimePacket;
import net.minecraft.network.packet.SignUpdatePacket;
import net.minecraft.network.packet.TeleportEntityPacket;
import net.minecraft.network.packet.TileUpdatePacket;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.Container;
import net.minecraft.world.inventory.AbstractContainerMenu;
import net.minecraft.world.inventory.ContainerMenu;
import net.minecraft.world.inventory.CraftingMenu;
import net.minecraft.world.inventory.FurnaceMenu;
import net.minecraft.world.inventory.TrapMenu;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.storage.MapSavedData;
import net.minecraft.world.level.storage.SavedDataStorage;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.level.tile.entity.DispenserTileEntity;
import net.minecraft.world.level.tile.entity.FurnaceTileEntity;
import net.minecraft.world.level.tile.entity.MobSpawnerTileEntity;
import net.minecraft.world.level.tile.entity.SignTileEntity;
import net.minecraft.world.level.tile.entity.TileEntity;

/**
 * Prints reference data for pc-client's scripted-server test (crates/client/tests/client_play.rs): b1.7.3's own
 * ClientConnection handlers, on a MultiPlayerLevel, fed a script of packets from a pretend server, ticked as
 * Minecraft.tick ticked a multiplayer client. After each tick, every entity in the level and the local player's
 * health, as the handlers and the entity ticks left them; and every packet the client sent. Then signs, a spawner,
 * the inventory, a chest, a furnace and a workbench opened and clicked as the player clicks in their screens, and a
 * map: after each tick, the block entities, the menus and the stack on the cursor.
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
 * b1.7.3's container screens cannot be made here: their class holds an ItemRenderer, which needs LWJGL. MenuScreen
 * stands in for them and does what they did to the player: the menu their constructors made (LocalPlayer's open
 * methods, here RefPlayer's), init making it the player's open one (AbstractContainerScreen.init), and removed when
 * the screen goes (AbstractContainerScreen.removed, and CraftingScreen.removed, which lets its menu hear it).
 * Minecraft.setScreen's part that matters to them is RefMinecraft's.
 *
 * b1.7.3's multiplayer had no packet for a block entity's state but signs'. The port's BlockEntityData stands for
 * what singleplayer's client saw: the server's block entity. Here the pretend server's tag is loaded into the block
 * entity at its place, as the port's handler does.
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
 *   click SLOT BUTTON SHIFT            the player clicks a slot of the open menu's screen (between ticks)
 *   clicked ITEM                       what handleInventoryMouseClick returned
 *   playerclose                        the player closes the container's screen (between ticks)
 *   sent click CID SLOT BUTTON UID SHIFT ID COUNT AUX, sent ack CID UID ACCEPTED, sent close CID
 *   be X Y Z KIND ...                  each block entity in the level's list after the tick: a spawner's mob, delay
 *                                      and spin, a sign's lines
 *   inv SLOT:ITEM ...                  the inventory menu's slots that hold something, after the tick
 *   carried ITEM                       the stack on the cursor
 *   menu CID KIND SLOT:ITEM ...        the open menu, when it is not the inventory's
 *   furnace TICKCOUNT LITTIME LITDURATION   the open furnace menu's furnace
 *   map AUX HASH TYPE,X,Z,ROT ...      a map's data: Arrays.hashCode of its colours, and its markers
 * An ITEM is ID:COUNT:AUX:POPTIME, or - for none.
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

        /** Minecraft.setScreen's part that matters to a container screen: the old one removed, the new one's init. */
        public void setScreen(Screen screen) {
            if (this.screen instanceof MenuScreen) {
                this.screen.removed();
            }
            this.screen = screen;
            if (screen instanceof MenuScreen) {
                screen.init(this, 427, 240);
            }
        }
    }

    /** A container screen, as far as the player sees it (see the class comment). */
    static class MenuScreen extends Screen {
        final AbstractContainerMenu menu;

        MenuScreen(AbstractContainerMenu menu) {
            this.menu = menu;
        }

        public void init() {
            this.minecraft.player.containerMenu = this.menu;
        }

        public void removed() {
            this.minecraft.gameMode.handleCloseInventory(this.menu.containerId, this.minecraft.player);
            if (this.menu instanceof CraftingMenu) {
                this.menu.removed(this.minecraft.player);
            }
        }
    }

    /** MultiplayerLocalPlayer whose container screens are MenuScreens, made as LocalPlayer's open methods made theirs. */
    static class RefPlayer extends MultiplayerLocalPlayer {
        RefPlayer(Minecraft minecraft, Level level, User user, ClientConnection connection) {
            super(minecraft, level, user, connection);
        }

        public void openContainer(Container container) {
            this.minecraft.setScreen(new MenuScreen(new ContainerMenu(this.inventory, container)));
        }

        public void startCrafting(int x, int y, int z) {
            this.minecraft.setScreen(new MenuScreen(new CraftingMenu(this.inventory, this.level, x, y, z)));
        }

        public void openFurnace(FurnaceTileEntity furnace) {
            this.minecraft.setScreen(new MenuScreen(new FurnaceMenu(this.inventory, furnace)));
        }

        public void openTrap(DispenserTileEntity trap) {
            this.minecraft.setScreen(new MenuScreen(new TrapMenu(this.inventory, trap)));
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
            } else if (packet instanceof ContainerClickPacket p) {
                out.append("sent click ").append(p.containerId).append(' ').append(p.slotNum).append(' ')
                        .append(p.buttonNum).append(' ').append(p.uid).append(' ').append(b(p.shiftDown)).append(' ')
                        .append(p.item == null ? "-1 0 0" : p.item.id + " " + p.item.count + " " + p.item.getAuxValue())
                        .append('\n');
            } else if (packet instanceof ContainerAckPacket p) {
                out.append("sent ack ").append(p.containerId).append(' ').append(p.uid).append(' ')
                        .append(b(p.accepted)).append('\n');
            } else if (packet instanceof ContainerClosePacket p) {
                out.append("sent close ").append(p.containerId).append('\n');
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
        // ClientConnection's field initialiser: the maps' store, which outlives each level.
        connection.savedDataStorage = new SavedDataStorage(null);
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
            // MultiPlayerGameMode.createPlayer, with the stand-in screens.
            minecraft.player = new RefPlayer(minecraft, level, minecraft.user, connection);
            minecraft.player.resetPos();
            minecraft.gameMode.initPlayer(minecraft.player);
            minecraft.player.input = new KeyboardInput(minecraft.options);
            minecraft.gameMode.adjustPlayer(minecraft.player);
            level.loadPlayer(minecraft.player);
            minecraft.player.dimension = 0;
            minecraft.screen = (Screen) LocalPlayerRef.unsafe().allocateInstance(ReceivingLevelScreen.class);
            minecraft.player.entityId = id;
        } catch (Exception e) {
            throw new RuntimeException(e);
        }
    }

    /** Minecraft.tick's multiplayer level half: the open screen reads the connection, then the level ticks. */
    static void tick() throws Exception {
        out.append("tick\n");
        if (level == null || minecraft.screen instanceof ReceivingLevelScreen) {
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
        for (TileEntity te : level.tileEntityList) {
            CompoundTag tag = new CompoundTag();
            te.save(tag);
            out.append("be ").append(te.x).append(' ').append(te.y).append(' ').append(te.z).append(' ')
                    .append(tag.getString("id"));
            if (te instanceof MobSpawnerTileEntity m) {
                out.append(' ').append(m.getEntityId()).append(' ').append(m.spawnDelay).append(' ').append(d(m.spin))
                        .append(' ').append(d(m.oSpin));
            } else if (te instanceof SignTileEntity sign) {
                out.append(' ').append(String.join("|", sign.messages));
            }
            out.append('\n');
        }
        if (showMenus) {
            out.append("inv").append(slots(p.inventoryMenu)).append('\n');
            out.append("carried ").append(item(p.inventory.getCarried())).append('\n');
            AbstractContainerMenu menu = p.containerMenu;
            if (menu != p.inventoryMenu) {
                out.append("menu ").append(menu.containerId).append(' ').append(menu.getClass().getSimpleName())
                        .append(slots(menu)).append('\n');
            }
            if (menu instanceof FurnaceMenu) {
                FurnaceTileEntity f = (FurnaceTileEntity) get(menu, FurnaceMenu.class, "furnace");
                out.append("furnace ").append(f.tickCount).append(' ').append(f.litTime).append(' ')
                        .append(f.litDuration).append('\n');
            }
        }
        out.append("pl ").append(p.health).append(' ').append(p.hurtTime).append(' ').append(p.invulnerableTime)
                .append('\n');
    }

    static boolean showMenus;

    static String item(ItemInstance i) {
        return i == null ? "-" : i.id + ":" + i.count + ":" + i.getAuxValue() + ":" + i.popTime;
    }

    /** The menu's slots that hold something, each as " SLOT:ITEM". */
    static String slots(AbstractContainerMenu menu) {
        StringBuilder s = new StringBuilder();
        for (int i = 0; i < menu.slots.size(); i++) {
            ItemInstance it = menu.slots.get(i).getItem();
            if (it != null) {
                s.append(' ').append(i).append(':').append(item(it));
            }
        }
        return s.toString();
    }

    static void mapLine(int aux) {
        MapSavedData data = (MapSavedData) level.getSavedData(MapSavedData.class, "map_" + aux);
        out.append("map ").append(aux);
        if (data == null) {
            out.append(" -\n");
            return;
        }
        out.append(' ').append(Arrays.hashCode(data.colors));
        for (MapSavedData.MapMarker m : data.markers) {
            out.append(' ').append(m.type).append(',').append(m.x).append(',').append(m.z).append(',')
                    .append(m.rotation);
        }
        out.append('\n');
    }

    // ---- The player at the screens -------------------------------------------------------------------------------------

    /** AbstractContainerScreen.mouseClicked: the game mode clicks the open menu under the screen's container id. */
    static void click(int slot, int button, boolean shift) {
        out.append("click ").append(slot).append(' ').append(button).append(' ').append(b(shift)).append('\n');
        LocalPlayer p = minecraft.player;
        ItemInstance r = minecraft.gameMode.handleInventoryMouseClick(p.containerMenu.containerId, slot, button, shift, p);
        out.append("clicked ").append(item(r)).append('\n');
    }

    /** The screen's escape key. */
    static void playerClose() {
        out.append("playerclose\n");
        minecraft.player.closeContainer();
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

    static ItemInstance stack(int[] i) {
        return i == null ? null : new ItemInstance(i[0], i[1], i[2]);
    }

    static String stackText(int[] i) {
        return i == null ? "-" : i[0] + ":" + i[1] + ":" + i[2];
    }

    static void sendOpen(int id, int type, String title, int size) {
        ContainerOpenPacket p = new ContainerOpenPacket();
        p.containerId = id;
        p.type = type;
        p.title = title;
        p.size = size;
        send("open " + id + " " + type + " " + title + " " + size, p);
    }

    static void sendSlot(int id, int slot, int[] item) {
        ContainerSetSlotPacket p = new ContainerSetSlotPacket();
        p.containerId = id;
        p.slot = slot;
        p.item = stack(item);
        send("slot " + id + " " + slot + " " + stackText(item), p);
    }

    static void sendContent(int id, int[][] items) {
        ContainerSetContentPacket p = new ContainerSetContentPacket();
        p.containerId = id;
        p.items = new ItemInstance[items.length];
        StringBuilder line = new StringBuilder("content " + id);
        for (int i = 0; i < items.length; i++) {
            p.items[i] = stack(items[i]);
            line.append(' ').append(stackText(items[i]));
        }
        send(line.toString(), p);
    }

    static void sendData(int id, int dataId, int value) {
        ContainerSetDataPacket p = new ContainerSetDataPacket();
        p.containerId = id;
        p.id = dataId;
        p.value = value;
        send("data " + id + " " + dataId + " " + value, p);
    }

    static void sendAck(int id, int uid, boolean accepted) {
        ContainerAckPacket p = new ContainerAckPacket();
        p.containerId = id;
        p.uid = (short) uid;
        p.accepted = accepted;
        send("ack " + id + " " + uid + " " + b(accepted), p);
    }

    static void sendClose(int id) {
        ContainerClosePacket p = new ContainerClosePacket();
        p.containerId = id;
        send("close " + id, p);
    }

    static void sendSign(int x, int y, int z, String[] lines) {
        SignUpdatePacket p = new SignUpdatePacket();
        p.x = x;
        p.y = y;
        p.z = z;
        p.lines = lines;
        send("sign " + x + " " + y + " " + z + " " + String.join("|", lines), p);
    }

    /** The port's BlockEntityData for a spawner (see the class comment): its tag, loaded where a spawner stands. */
    static void sendSpawner(int x, int y, int z, String mob, int delay) {
        out.append("pk spawner ").append(x).append(' ').append(y).append(' ').append(z).append(' ').append(mob)
                .append(' ').append(delay).append('\n');
        connection.queue.add((Runnable) () -> {
            CompoundTag tag = new CompoundTag();
            tag.putString("id", "MobSpawner");
            tag.putInt("x", x);
            tag.putInt("y", y);
            tag.putInt("z", z);
            tag.putString("EntityId", mob);
            tag.putShort("Delay", (short) delay);
            if (level.hasChunkAt(x, y, z)) {
                TileEntity te = level.getTileEntity(x, y, z);
                if (te instanceof MobSpawnerTileEntity) {
                    te.load(tag);
                }
            }
        });
    }

    static void sendMap(int aux, byte[] data) {
        ItemDataPacket p = new ItemDataPacket();
        p.itemId = (short) Item.map.id;
        p.auxValue = (short) aux;
        p.data = data;
        StringBuilder hex = new StringBuilder();
        for (byte v : data) {
            hex.append(String.format("%02x", v & 255));
        }
        send("map " + aux + " " + hex, p);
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
        containers();
    }

    static final int[] PLANKS = {5, 1, 0};

    /** Block entities, the inventory, a chest, a furnace, a workbench and a map. */
    static void containers() throws Exception {
        showMenus = true;
        // A sign post with the server's lines; a spawner whose mob the server names.
        sendTile(6, 64, 10, 63, 4);
        sendSign(6, 64, 10, new String[] {"Hello", "b1.7.3", "", "four"});
        sendTile(10, 64, 6, 52, 0);
        sendSpawner(10, 64, 6, "Skeleton", 7);
        ticks(3);

        // The inventory as the server fills it: planks on the grid, a helmet, stone, coal, planks and diamonds.
        sendContent(0, new int[][] {null, PLANKS, null, PLANKS, null, {298, 1, 3}, null, null, null, {4, 64, 0}, null,
                null, {263, 10, 0}, null, null, null, null, null, null, null, null, null, null, null, null, null, null,
                null, null, null, null, null, null, null, null, null, {5, 20, 0}, {264, 3, 0}});
        ticks(1);
        // Hotbar slots that gain items pop; one outside the hotbar is set while the inventory menu is the open one.
        sendSlot(0, 38, new int[] {4, 5, 0});
        sendSlot(0, 38, new int[] {4, 7, 0});
        sendSlot(0, 38, new int[] {4, 2, 0});
        sendSlot(0, 10, new int[] {263, 2, 0});
        ticks(2);

        // Clicks in the inventory: the crafted sticks, stone carried, split and thrown, planks shifted.
        click(0, 0, false);
        click(9, 0, false);
        click(11, 1, false);
        click(-999, 1, false);
        click(9, 0, false);
        click(36, 0, true);
        click(44, 0, false);
        ticks(1);
        sendAck(0, 1, true);
        sendAck(0, 2, false);
        sendAck(7, 3, false);
        ticks(1);

        // A chest: the server's title and size, its contents, one slot, then the cursor.
        sendOpen(3, 0, "Chest", 27);
        sendContent(3, new int[][] {{262, 16, 0}, null, null, null, {264, 2, 0}, {1, 30, 0}});
        ticks(1);
        sendSlot(3, 7, new int[] {280, 4, 0});
        sendSlot(-1, 0, new int[] {280, 4, 0});
        ticks(1);
        click(5, 0, false);
        click(0, 0, true);
        click(30, 1, false);
        click(7, 0, false);
        ticks(1);
        // With the chest open, the inventory menu takes a hotbar slot but not another.
        sendSlot(0, 12, new int[] {263, 5, 0});
        sendSlot(0, 40, new int[] {263, 5, 0});
        sendSlot(3, 1, new int[] {1, 1, 0});
        sendAck(3, 3, false);
        ticks(1);
        playerClose();
        ticks(1);

        // A furnace: its contents, and its progress as data; data for another container is not its.
        sendOpen(4, 2, "Furnace", 3);
        sendContent(4, new int[][] {{15, 3, 0}, {263, 2, 0}, {265, 1, 0}});
        sendData(4, 0, 77);
        sendData(4, 1, 150);
        sendData(4, 2, 300);
        sendData(9, 0, 5);
        ticks(1);
        sendData(4, 0, 78);
        sendData(4, 1, 149);
        ticks(1);
        click(2, 0, false);
        ticks(1);
        // The server closes it; the client says so back.
        sendClose(4);
        ticks(1);

        // A dispenser, replaced by a workbench before the player closes it.
        sendOpen(6, 3, "Trap", 9);
        sendContent(6, new int[][] {{262, 5, 0}, null, {344, 3, 0}});
        ticks(1);
        click(0, 1, false);
        sendOpen(5, 1, "Crafting", 9);
        ticks(1);
        // The grid crafts on the client: planks from the cursor, two in a column make sticks.
        sendSlot(-1, 0, new int[] {5, 8, 0});
        ticks(1);
        click(1, 1, false);
        click(4, 1, false);
        click(10, 0, false);
        click(0, 0, false);
        click(0, 0, true);
        ticks(1);
        // Another menu takes the workbench's place while the cursor holds sticks: the workbench screen throws them.
        sendOpen(8, 0, "Large chest", 54);
        ticks(1);
        sendClose(8);
        ticks(1);

        // A map: a column of colours, then its markers.
        byte[] column = new byte[103];
        column[0] = 0;
        column[1] = 5;
        column[2] = 10;
        for (int i = 0; i < 100; i++) {
            column[i + 3] = (byte) (i * 7 + 3);
        }
        sendMap(0, column);
        sendMap(0, new byte[] {1, (byte) (3 << 4), 10, -20, (byte) (12 << 4 | 1), -128, 127});
        ticks(1);
        mapLine(0);
        byte[] column2 = {0, 127, 0, 44, 45, 46, 47};
        sendMap(0, column2);
        ticks(1);
        mapLine(0);
        ticks(2);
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
