import java.lang.reflect.Field;
import java.nio.charset.StandardCharsets;
import net.minecraft.client.Minecraft;
import net.minecraft.client.Options;
import net.minecraft.client.User;
import net.minecraft.client.gui.AchievementScreen;
import net.minecraft.client.gui.Button;
import net.minecraft.client.gui.ChatScreen;
import net.minecraft.client.gui.DeathScreen;
import net.minecraft.client.gui.EffectsScreen;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.Gui;
import net.minecraft.client.gui.InBedScreen;
import net.minecraft.client.gui.PauseScreen;
import net.minecraft.client.gui.Screen;
import net.minecraft.client.gui.ScreenSizeCalculator;
import net.minecraft.client.gui.ScrolledSelectionList;
import net.minecraft.client.gui.StatisticsScreen;
import net.minecraft.client.gui.inventory.AbstractContainerScreen;
import net.minecraft.client.gui.inventory.ContainerScreen;
import net.minecraft.client.gui.inventory.CraftingScreen;
import net.minecraft.client.gui.inventory.FurnaceScreen;
import net.minecraft.client.gui.inventory.InventoryScreen;
import net.minecraft.client.gui.inventory.TextEditScreen;
import net.minecraft.client.gui.inventory.TrapScreen;
import net.minecraft.client.multiplayer.ClientConnection;
import net.minecraft.client.multiplayer.DisconnectedScreen;
import net.minecraft.client.multiplayer.MultiPlayerGameMode;
import net.minecraft.client.multiplayer.MultiplayerLocalPlayer;
import net.minecraft.client.multiplayer.ReceivingLevelScreen;
import net.minecraft.client.renderer.GameRenderer;
import net.minecraft.client.renderer.Textures;
import net.minecraft.client.renderer.entity.ItemRenderer;
import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.world.SimpleContainer;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.tile.entity.DispenserTileEntity;
import net.minecraft.world.level.tile.entity.FurnaceTileEntity;
import net.minecraft.world.level.tile.entity.SignTileEntity;

/**
 * Reference data from the Java PrimeCraft for WP19's parity tests (crates/client/tests/gui_parity.rs): the GUI's
 * scale, where every screen lays out its buttons and its picture at several window sizes and GUI scales, which slot a
 * click on a container screen means, and what the HUD draws for players in many states. The game's classes run with
 * no OpenGL context through GlStubAgent; EntityRef.java and LocalPlayerRef.java (next to this file) give the headless
 * level and player.
 *
 *   JDK="C:/Program Files/Java/jdk-25/bin"
 *   (build target/glstub/agent.jar as agent/GlStubAgent.java says, and target/entityref/agent.jar as
 *    agent/EntityRefAgent.java says)
 *   L=D:/Downoloads/MinecraftMod/libraries/org/lwjgl/lwjgl/3.4.3
 *   CP="D:/Downoloads/MinecraftMod/minecraft/bin;$L/lwjgl-3.4.3.jar;$L/lwjgl-3.4.3-natives-windows.jar"
 *   CP="$CP;D:/Downoloads/MinecraftMod/minecraft/jars/deobfuscated.jar;target/glstub/agent.jar;target/entityref/agent.jar"
 *   "$JDK/java" -javaagent:target/glstub/agent.jar -javaagent:target/entityref/agent.jar -cp "$CP" \
 *     tools/java-ref/GuiRef.java > crates/client/tests/data/gui.txt.new
 *   gzip -9n < crates/client/tests/data/gui.txt.new > crates/client/tests/data/gui.txt.gz && rm crates/client/tests/data/gui.txt.new
 *
 * The font is built from b1.7.3's font sheet and PrimeCraft's Cyrillic page, read where they are, for its widths only;
 * nothing of them is written. Keep this file ASCII. Strings are written as hex UTF-8.
 *
 * Lines:
 *   scale W H GS   SCALE GW GH EXACTW EXACTH              ScreenSizeCalculator for a window and a guiScale
 *   screen NAME W H GS                                    a screen laid out for that window (its GUI size is scale's)
 *   button ID X Y W H ACTIVE MSG                          each of its buttons
 *   picture LEFT TOP IMAGEW IMAGEH                        a container screen's picture
 *   list Y0 Y1 ITEMHEIGHT                                 each of the statistics' lists
 *   crow NAME W H GS Y  X0 S0  X1 S1 ...                  a row of left clicks on a container screen: from X0 the
 *                                                         click means slot S0 (-1 none, -999 outside), from X1 S1...
 *   hud NAME W H GS A                                     the HUD drawn at partial tick A, then what it drew:
 *   blit PATH IW IH U V X Y W H                           blitImage
 *   fill X0 Y0 X1 Y1 COL                                  fill
 *   text SHADOW X Y COL MSG                               font.draw (0) or font.drawShadow (1)
 *   item ID AUX COUNT X Y                                 renderGuiItem
 *   deco ID COUNT DAMAGE X Y                              renderGuiItemDecorations
 */
public class GuiRef {
    static final StringBuilder out = new StringBuilder();

    static String hex(String s) {
        StringBuilder b = new StringBuilder();
        for (byte c : s.getBytes(StandardCharsets.UTF_8)) {
            b.append(String.format("%02x", c & 0xFF));
        }
        return b.length() == 0 ? "-" : b.toString();
    }

    static void set(Object o, Class<?> c, String name, Object value) throws Exception {
        Field f = c.getDeclaredField(name);
        f.setAccessible(true);
        f.set(o, value);
    }

    static Object get(Object o, Class<?> c, String name) throws Exception {
        Field f = c.getDeclaredField(name);
        f.setAccessible(true);
        return f.get(o);
    }

    // ---- What the HUD draws, written down --------------------------------------------------------------------------

    /** The font: its widths are the real font's; what it draws is written down. */
    static class RecFont extends Font {
        RecFont(Options options, Textures textures) {
            super(options, "/font/default.png", textures);
        }

        public void drawShadow(String str, int x, int y, int color) {
            out.append("text 1 ").append(x).append(' ').append(y).append(' ').append(color).append(' ').append(hex(str)).append('\n');
        }

        public void draw(String str, int x, int y, int color) {
            out.append("text 0 ").append(x).append(' ').append(y).append(' ').append(color).append(' ').append(hex(str)).append('\n');
        }
    }

    static class RecItems extends ItemRenderer {
        public void renderGuiItem(Font font, Textures textures, ItemInstance item, int x, int y) {
            if (item != null) {
                out.append("item ").append(item.id).append(' ').append(item.getAuxValue()).append(' ').append(item.count)
                    .append(' ').append(x).append(' ').append(y).append('\n');
            }
        }

        public void renderGuiItemDecorations(Font font, Textures textures, ItemInstance item, int x, int y) {
            if (item != null) {
                out.append("deco ").append(item.id).append(' ').append(item.count).append(' ').append(item.getDamageValue())
                    .append(' ').append(x).append(' ').append(y).append('\n');
            }
        }
    }

    static class RecGui extends Gui {
        RecGui(Minecraft minecraft) {
            super(minecraft);
        }

        public void blitImage(Textures textures, String path, int imageW, int imageH, int u, int v, int x, int y, int w, int h) {
            out.append("blit ").append(path).append(' ').append(imageW).append(' ').append(imageH).append(' ').append(u)
                .append(' ').append(v).append(' ').append(x).append(' ').append(y).append(' ').append(w).append(' ')
                .append(h).append('\n');
        }

        protected void fill(int x0, int y0, int x1, int y1, int col) {
            out.append("fill ").append(x0).append(' ').append(y0).append(' ').append(x1).append(' ').append(y1).append(' ')
                .append(col).append('\n');
        }
    }

    /** A game mode that writes down the clicks a container screen makes. */
    static class RecGameMode extends MultiPlayerGameMode {
        RecGameMode() {
            super(null, null);
        }

        public net.minecraft.world.item.ItemInstance handleInventoryMouseClick(int containerId, int slotNum, int buttonNum, boolean shiftDown, Player player) {
            clicked = slotNum;
            return null;
        }
    }

    static int clicked;

    // ---- The game ----------------------------------------------------------------------------------------------------

    static Minecraft mc;
    static MultiplayerLocalPlayer player;

    static void makeGame() throws Exception {
        LocalPlayerRef.makeMinecraft();
        mc = LocalPlayerRef.minecraft;
        sun.misc.Unsafe u = LocalPlayerRef.unsafe();
        Textures textures = (Textures) u.allocateInstance(Textures.class);
        mc.textures = textures;
        mc.font = new RecFont(mc.options, textures);
        mc.user = new User("ref", "-");
        mc.gameMode = (MultiPlayerGameMode) u.allocateInstance(RecGameMode.class);
        GameRenderer gr = (GameRenderer) u.allocateInstance(GameRenderer.class);
        set(gr, GameRenderer.class, "mc", mc);
        mc.gameRenderer = gr;
        set(null, Gui.class, "itemRenderer", new RecItems());
        LocalPlayerRef.level = LocalPlayerRef.buildLevel();
        EntityRef.resetRandoms();
        ClientConnection connection = (ClientConnection) u.allocateInstance(LocalPlayerRef.RecordingConnection.class);
        player = new MultiplayerLocalPlayer(mc, LocalPlayerRef.level, new User("ref", "-"), connection);
        player.moveTo(0.5, 64.0 + 1.62F, 0.5, 0.0F, 0.0F);
        LocalPlayerRef.level.addEntity(player);
        mc.player = player;
        mc.cameraTargetPlayer = player;
        mc.level = null;
    }

    static final int[][] SIZES = {{854, 480}, {1280, 720}, {1920, 1080}, {1366, 768}, {640, 480}, {1024, 768}, {320, 240}};

    // ---- Screens -----------------------------------------------------------------------------------------------------

    interface Make {
        Screen make() throws Exception;
    }

    static void screen(String name, Make make) throws Exception {
        for (int[] size : SIZES) {
            for (int gs = 0; gs <= 3; gs++) {
                mc.options.guiScale = gs;
                mc.width = size[0];
                mc.height = size[1];
                ScreenSizeCalculator ssc = new ScreenSizeCalculator(mc.options, size[0], size[1]);
                Screen s = make.make();
                mc.screen = s;
                s.init(mc, ssc.getWidth(), ssc.getHeight());
                out.append("screen ").append(name).append(' ').append(size[0]).append(' ').append(size[1]).append(' ')
                    .append(gs).append('\n');
                for (Button b : s.getButtons()) {
                    out.append("button ").append(b.id).append(' ').append(b.x).append(' ').append(b.y).append(' ')
                        .append(b.getWidth()).append(' ').append(b.getHeight()).append(' ').append(b.active ? 1 : 0)
                        .append(' ').append(hex(b.msg)).append('\n');
                }
                if (s instanceof AbstractContainerScreen c) {
                    out.append("picture ").append(c.getLeftPos()).append(' ').append(c.getTopPos()).append(' ')
                        .append(get(c, AbstractContainerScreen.class, "imageWidth")).append(' ')
                        .append(get(c, AbstractContainerScreen.class, "imageHeight")).append('\n');
                }
                if (s instanceof StatisticsScreen) {
                    for (String list : new String[] {"generalList", "blocksList", "itemsList"}) {
                        Object l = get(s, StatisticsScreen.class, list);
                        out.append("list ").append(get(l, ScrolledSelectionList.class, "y0")).append(' ')
                            .append(get(l, ScrolledSelectionList.class, "y1")).append(' ')
                            .append(get(l, ScrolledSelectionList.class, "itemHeight")).append('\n');
                    }
                }
            }
        }
        mc.screen = null;
    }

    /** Rows of left clicks over a container screen, at one window size. */
    static void clicks(String name, Make make, int w, int h, int gs) throws Exception {
        mc.options.guiScale = gs;
        mc.width = w;
        mc.height = h;
        ScreenSizeCalculator ssc = new ScreenSizeCalculator(mc.options, w, h);
        Screen s = make.make();
        mc.screen = s;
        s.init(mc, ssc.getWidth(), ssc.getHeight());
        AbstractContainerScreen c = (AbstractContainerScreen) s;
        int iw = (Integer) get(c, AbstractContainerScreen.class, "imageWidth");
        int ih = (Integer) get(c, AbstractContainerScreen.class, "imageHeight");
        int left = c.getLeftPos();
        int top = c.getTopPos();
        for (int y = top - 3; y < top + ih + 3; y++) {
            out.append("crow ").append(name).append(' ').append(w).append(' ').append(h).append(' ').append(gs).append(' ')
                .append(y);
            int last = Integer.MIN_VALUE;
            for (int x = left - 3; x < left + iw + 3; x++) {
                clicked = -1;
                s.simulateMouseClick(x, y, 0);
                player.inventory.setCarried(null);
                if (clicked != last) {
                    out.append(' ').append(x).append(' ').append(clicked);
                    last = clicked;
                }
            }
            out.append('\n');
        }
        mc.screen = null;
    }

    // ---- The HUD -----------------------------------------------------------------------------------------------------

    static void hud(String name, int w, int h, int gs, float a, Gui gui) {
        mc.options.guiScale = gs;
        mc.width = w;
        mc.height = h;
        out.append("hud ").append(name).append(' ').append(w).append(' ').append(h).append(' ').append(gs).append(' ')
            .append(Float.floatToRawIntBits(a)).append('\n');
        gui.render(a, mc.screen != null, 0, 0);
    }

    /** The player as a scenario wants it, under water or on the grass. */
    static void place(boolean underWater) {
        if (underWater) {
            player.moveTo(10.5, 60.0 + 1.62F, 0.5, 0.0F, 0.0F);
        } else {
            player.moveTo(0.5, 64.0 + 1.62F, 0.5, 0.0F, 0.0F);
        }
    }

    static void hudCases() throws Exception {
        Gui gui = new RecGui(mc);
        mc.gui = gui;
        ItemInstance[] hotbar = {
            new ItemInstance(1, 1, 0), new ItemInstance(3, 64, 0), new ItemInstance(276, 1, 400), new ItemInstance(260, 5, 0),
            new ItemInstance(50, 33, 0), null, new ItemInstance(35, 7, 14), null, new ItemInstance(325, 1, 0)
        };
        for (int i = 0; i < 9; i++) {
            player.inventory.items[i] = hotbar[i];
        }
        int n = 0;
        int[] healths = {20, 19, 13, 5, 4, 3, 1, 0};
        int[] lastHealths = {20, 18, 7, 1};
        int[] invulnerables = {0, 3, 9, 10, 12, 13, 16, 19, 20};
        int[] ticks = {0, 1, 5, 77, 1234};
        for (int health : healths) {
            for (int lastHealth : lastHealths) {
                for (int inv : invulnerables) {
                    int tick = ticks[n % ticks.length];
                    set(gui, Gui.class, "tickCount", tick);
                    player.health = health;
                    player.lastHealth = lastHealth;
                    player.invulnerableTime = inv;
                    player.inventory.selected = n % 9;
                    hud("h" + health + "_" + lastHealth + "_" + inv + "_" + tick, 854, 480, 0, 0.0F, gui);
                    n++;
                }
            }
        }
        // Armour: none, then helmet, chestplate, leggings and boots of each kind, worn down.
        player.health = 20;
        player.invulnerableTime = 0;
        int[][] armour = {{298, 299, 300, 301}, {302, 303, 304, 305}, {306, 307, 308, 309}, {310, 311, 312, 313}, {314, 315, 316, 317}};
        for (int k = 0; k < armour.length; k++) {
            for (int worn = 0; worn <= 4; worn++) {
                for (int i = 0; i < 4; i++) {
                    player.inventory.armor[3 - i] = i < worn ? new ItemInstance(armour[k][i], 1, k * 7 + i * 3) : null;
                }
                hud("armour" + k + "_" + worn, 1920, 1080, 2, 0.5F, gui);
            }
        }
        for (int i = 0; i < 4; i++) {
            player.inventory.armor[i] = null;
        }
        // Air under water.
        place(true);
        for (int air : new int[] {300, 299, 298, 271, 270, 150, 31, 30, 29, 2, 1, 0, -19}) {
            player.airSupply = air;
            hud("air" + air, 854, 480, 0, 0.25F, gui);
        }
        player.airSupply = 300;
        place(false);
        // Items popping as they are picked up, at partial ticks.
        player.inventory.items[1].popTime = 5;
        player.inventory.items[4].popTime = 2;
        for (float a : new float[] {0.0F, 0.5F, 0.99F}) {
            hud("pop" + a, 854, 480, 0, a, gui);
        }
        player.inventory.items[1].popTime = 0;
        player.inventory.items[4].popTime = 0;
        // Sleeping: the fade.
        for (int sleep : new int[] {1, 50, 99, 100, 101, 105, 110}) {
            set(player, Player.class, "sleepCounter", sleep);
            hud("sleep" + sleep, 854, 480, 0, 0.0F, gui);
        }
        set(player, Player.class, "sleepCounter", 0);
        // Chat: lines added over time, fading, then the chat open; a line too long, cut.
        String[] lines = {
            "Hello", "The second line", "\u00a7eA yellow line", "A line long enough that the chat has to cut it into two lines, as b1.7.3's did",
            "\u041f\u0440\u0438\u0432\u0435\u0442, \u043c\u0438\u0440!"
        };
        for (int i = 0; i < 12; i++) {
            gui.addMessage(lines[i % lines.length] + " " + i);
            for (int t = 0; t < 17; t++) {
                gui.tick();
            }
        }
        for (int step = 0; step < 6; step++) {
            hud("chat" + step, 854, 480, 0, 0.0F, gui);
            for (int t = 0; t < 7; t++) {
                gui.tick();
            }
        }
        for (int t = 0; t < 300; t++) {
            gui.tick();
        }
        hud("chat_faded", 854, 480, 0, 0.0F, gui);
        mc.screen = new ChatScreen();
        hud("chat_open", 854, 480, 0, 0.0F, gui);
        mc.screen = null;
        // The record's name, in its shifting colours as it fades.
        gui.setNowPlaying("C418 - 13");
        for (int t = 0; t < 62; t += 3) {
            hud("record" + t, 854, 480, 0, 0.3F, gui);
            gui.tick();
            gui.tick();
            gui.tick();
        }
    }

    public static void main(String[] args) throws Exception {
        makeGame();
        int[][] scaleSizes = {{854, 480}, {1280, 720}, {1920, 1080}, {1366, 768}, {640, 480}, {639, 479}, {320, 240},
            {300, 200}, {1281, 721}, {2560, 1440}, {3840, 2160}, {1, 1}, {960, 480}, {800, 1200}};
        for (int[] size : scaleSizes) {
            for (int gs = 0; gs <= 4; gs++) {
                mc.options.guiScale = gs;
                ScreenSizeCalculator ssc = new ScreenSizeCalculator(mc.options, size[0], size[1]);
                out.append("scale ").append(size[0]).append(' ').append(size[1]).append(' ').append(gs).append(' ')
                    .append(ssc.scale).append(' ').append(ssc.getWidth()).append(' ').append(ssc.getHeight()).append(' ')
                    .append(ssc.exactWidth).append(' ').append(ssc.exactHeight).append('\n');
            }
        }
        screen("pause", PauseScreen::new);
        screen("death", DeathScreen::new);
        screen("in_bed", InBedScreen::new);
        screen("chat", ChatScreen::new);
        screen("receiving", () -> new ReceivingLevelScreen(null));
        screen("disconnected", () -> new DisconnectedScreen("disconnect.lost", "disconnect.genericReason", "Server closed"));
        set(null, EffectsScreen.class, "tab", 0);
        screen("effects", EffectsScreen::new);
        set(null, EffectsScreen.class, "tab", 1);
        set(null, EffectsScreen.class, "itemPage", 0);
        screen("effects_items", EffectsScreen::new);
        set(null, EffectsScreen.class, "tab", 0);
        screen("achievements", () -> new AchievementScreen(mc.stats));
        screen("statistics", () -> new StatisticsScreen(new PauseScreen(), mc.stats));
        screen("sign", () -> new TextEditScreen(new SignTileEntity()));
        screen("inventory", () -> new InventoryScreen(player));
        screen("chest", () -> new ContainerScreen(player.inventory, new SimpleContainer("Chest", 27)));
        screen("large_chest", () -> new ContainerScreen(player.inventory, new SimpleContainer("Large chest", 54)));
        screen("crafting", () -> new CraftingScreen(player.inventory, LocalPlayerRef.level, 0, 64, 0));
        screen("furnace", () -> new FurnaceScreen(player.inventory, new FurnaceTileEntity()));
        screen("dispenser", () -> new TrapScreen(player.inventory, new DispenserTileEntity()));
        clicks("inventory", () -> new InventoryScreen(player), 854, 480, 0);
        clicks("large_chest", () -> new ContainerScreen(player.inventory, new SimpleContainer("Large chest", 54)), 1920, 1080, 3);
        clicks("furnace", () -> new FurnaceScreen(player.inventory, new FurnaceTileEntity()), 1366, 768, 2);
        hudCases();
        System.out.print(out);
    }
}
