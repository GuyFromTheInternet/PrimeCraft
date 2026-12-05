package net.minecraft.client.harness;

import java.util.Locale;
import net.minecraft.client.gui.AchievementScreen;
import net.minecraft.client.gui.Button;
import net.minecraft.client.gui.ChatScreen;
import net.minecraft.client.gui.ControlsScreen;
import net.minecraft.client.gui.CreateWorldScreen;
import net.minecraft.client.gui.DeathScreen;
import net.minecraft.client.gui.EffectsScreen;
import net.minecraft.client.gui.InBedScreen;
import net.minecraft.client.gui.JoinMultiplayerScreen;
import net.minecraft.client.gui.OptionsScreen;
import net.minecraft.client.gui.PauseScreen;
import net.minecraft.client.gui.Screen;
import net.minecraft.client.gui.ScreenSizeCalculator;
import net.minecraft.client.gui.SelectWorldScreen;
import net.minecraft.client.gui.StatisticsScreen;
import net.minecraft.client.gui.VideoSettingsScreen;
import net.minecraft.client.gui.inventory.AbstractContainerScreen;
import net.minecraft.client.gui.inventory.InventoryScreen;
import net.minecraft.client.platform.Keyboard;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.client.title.TitleScreen;
import net.minecraft.world.inventory.Slot;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.level.tile.entity.SignTileEntity;
import net.minecraft.world.level.tile.entity.TileEntity;
import org.lwjgl.glfw.GLFW;

/** Opening, reading and operating screens: menus, inventories, containers, chat and signs. */
final class GuiCommands {
    static final String SCREENS = "inventory, chat, pause, options, video, controls, achievements, stats, death, sleep, title, selectworld, createworld, "
        + "multiplayer; or crafting|chest|furnace|dispenser|sign <x> <y> <z>";
    /**
     * The game's class for each screen 'screen open' opens, then the names it goes by there (the first is the main one).
     * 'assert screen' accepts the same names, so a test can check for the screen it opened by the name it opened it with.
     */
    private static final String[][] SCREEN_NAMES = {
        {"InventoryScreen", "inventory"},
        {"EffectsScreen", "effects"},
        {"ChatScreen", "chat"},
        {"PauseScreen", "pause", "menu"},
        {"OptionsScreen", "options"},
        {"VideoSettingsScreen", "video", "videosettings"},
        {"ControlsScreen", "controls"},
        {"AchievementScreen", "achievements"},
        {"StatisticsScreen", "stats", "statistics"},
        {"DeathScreen", "death"},
        {"InBedScreen", "sleep", "bed", "inbed"},
        {"TitleScreen", "title"},
        {"SelectWorldScreen", "selectworld", "worlds"},
        {"CreateWorldScreen", "createworld"},
        {"JoinMultiplayerScreen", "multiplayer"},
        {"CraftingScreen", "crafting", "workbench"},
        {"ContainerScreen", "chest"},
        {"FurnaceScreen", "furnace"},
        {"TrapScreen", "dispenser"},
        {"TextEditScreen", "sign"}
    };

    private GuiCommands() {
    }

    static ScreenSizeCalculator guiSize(TestHarness h) {
        return new ScreenSizeCalculator(h.mc.options, h.mc.width, h.mc.height);
    }

    static Screen screen(TestHarness h) {
        if (h.mc.screen == null) {
            throw new HarnessException("No screen is open");
        }

        return h.mc.screen;
    }

    /** Reads x y in GUI coordinates, or in screenshot pixels with the 'px' flag. */
    static int[] guiPoint(TestHarness h, Args a, boolean pixels) {
        int x = a.nextInt("x");
        int y = a.nextInt("y");
        if (pixels) {
            ScreenSizeCalculator size = guiSize(h);
            x = x * size.getWidth() / h.mc.width;
            y = y * size.getHeight() / h.mc.height;
        }

        return new int[]{x, y};
    }

    static int mouseButton(Args a, String s) {
        switch (s.toLowerCase(Locale.ROOT)) {
            case "left":
            case "0":
                return 0;
            case "right":
            case "1":
                return 1;
            default:
                throw a.bad("mouse button (left or right)", s);
        }
    }

    /** The character a key types, for keys that type one. */
    static char keyChar(int code, String name) {
        if (name.length() == 1) {
            return name.charAt(0);
        }

        switch (code) {
            case GLFW.GLFW_KEY_ENTER:
                return '\r';
            case GLFW.GLFW_KEY_BACKSPACE:
                return '\b';
            case GLFW.GLFW_KEY_TAB:
                return '\t';
            case GLFW.GLFW_KEY_SPACE:
                return ' ';
            default:
                return '\0';
        }
    }

    /** The key that types a character on a US keyboard, or 0 when none matters. */
    static int keyForChar(char c) {
        if (c == ' ') {
            return GLFW.GLFW_KEY_SPACE;
        }

        if (c >= 'a' && c <= 'z' || c >= 'A' && c <= 'Z' || c >= '0' && c <= '9') {
            return Keyboard.getKeyIndex(String.valueOf(Character.toUpperCase(c)));
        }

        return 0;
    }

    static void register(CommandRegistry r) {
        r.group("screens and gui");
        r.add("screen", "[info [all] | open <name> [x y z] | close]",
            "Show the open screen (its buttons, slots, positions in GUI coordinates), open one (" + SCREENS + "), or close it.",
            (h, a, out) -> {
                String action = a.nextOr("info").toLowerCase(Locale.ROOT);
                switch (action) {
                    case "info": {
                        boolean all = a.flag("all");
                        a.end();
                        info(h, out, all);
                        return null;
                    }
                    case "open":
                        open(h, a, out);
                        info(h, out, false);
                        return null;
                    case "close":
                        a.end();
                        if (h.mc.screen instanceof AbstractContainerScreen && h.mc.player != null) {
                            h.mc.player.closeContainer();
                        } else {
                            h.mc.setScreen(null);
                        }

                        h.mouseOverride = false;
                        out.line("screen: " + describeScreen(h.mc.screen));
                        return null;
                    default:
                        throw a.bad("screen action", action);
                }
            });
        r.add("gui",
            "click <x> <y> [left|right] [px] | release <x> <y> [left|right] [px] | button <id|label> | slot <index>|outside [left|right] [shift] | "
                + "key <key> | type <text>",
            "Operate the open screen like a player. Coordinates are GUI units as 'screen' prints them, or screenshot pixels with 'px'. "
                + "'button' clicks a button by id or label; 'slot' clicks an inventory slot by index ('outside' drops what the cursor holds); "
                + "'key' presses one key (ESCAPE, RETURN, BACK, E, ...); 'type' types text into chat, signs and text boxes.",
            (h, a, out) -> {
                String action = a.next("action").toLowerCase(Locale.ROOT);
                Screen screen = screen(h);
                switch (action) {
                    case "click":
                    case "release": {
                        boolean px = a.flag("px");
                        int[] p = guiPoint(h, a, px);
                        int button = a.hasNext() ? mouseButton(a, a.next("button")) : 0;
                        a.end();
                        h.mouseOverride = true;
                        h.mouseX = p[0];
                        h.mouseY = p[1];
                        if (action.equals("click")) {
                            screen.simulateMouseClick(p[0], p[1], button);
                        }

                        if (h.mc.screen == screen) {
                            screen.simulateMouseRelease(p[0], p[1], button);
                        }

                        out.printf("%s at %d %d (GUI)", action, p[0], p[1]);
                        break;
                    }
                    case "button": {
                        String which = a.rest();
                        Button b = findButton(screen, which);
                        int cx = b.x + b.getWidth() / 2;
                        int cy = b.y + b.getHeight() / 2;
                        h.mouseOverride = true;
                        h.mouseX = cx;
                        h.mouseY = cy;
                        if (!b.active) {
                            out.line("warning: the button is disabled, so the click does nothing");
                        }

                        screen.simulateMouseClick(cx, cy, 0);
                        if (h.mc.screen == screen) {
                            screen.simulateMouseRelease(cx, cy, 0);
                        }

                        out.printf("clicked button %d \"%s\" at %d %d", b.id, b.msg, cx, cy);
                        break;
                    }
                    case "slot": {
                        boolean shift = a.flag("shift");
                        String which = a.next("slot");
                        int button = a.hasNext() ? mouseButton(a, a.next("button")) : 0;
                        a.end();
                        if (!(screen instanceof AbstractContainerScreen)) {
                            throw new HarnessException("The open screen has no slots");
                        }

                        AbstractContainerScreen cs = (AbstractContainerScreen)screen;
                        int slot;
                        if (which.equalsIgnoreCase("outside")) {
                            slot = -999;
                        } else {
                            try {
                                slot = Integer.parseInt(which);
                            } catch (NumberFormatException e) {
                                throw a.bad("slot index", which);
                            }

                            if (slot < 0 || slot >= cs.menu.slots.size()) {
                                throw new HarnessException("Slot " + slot + " does not exist; this screen has slots 0-" + (cs.menu.slots.size() - 1));
                            }

                            Slot s = cs.menu.slots.get(slot);
                            h.mouseOverride = true;
                            h.mouseX = cs.getLeftPos() + s.x + 8;
                            h.mouseY = cs.getTopPos() + s.y + 8;
                        }

                        LocalPlayer player = h.player();
                        h.mc.gameMode.handleInventoryMouseClick(cs.menu.containerId, slot, button, shift && slot != -999, player);
                        if (slot >= 0) {
                            out.printf("slot %d now holds %s", slot, Registries.itemName(cs.menu.slots.get(slot).getItem()));
                        }

                        out.line("cursor holds " + Registries.itemName(player.inventory.getCarried()));
                        break;
                    }
                    case "key": {
                        String name = a.next("key");
                        a.end();
                        int code = PlayerCommands.keyCode(h, name);
                        screen.simulateKeyPress(keyChar(code, name), code);
                        out.printf("pressed %s (key code %d)", name, code);
                        break;
                    }
                    case "type": {
                        String text = a.rest();
                        for (int i = 0; i < text.length() && h.mc.screen == screen; i++) {
                            char c = text.charAt(i);
                            screen.simulateKeyPress(c, keyForChar(c));
                        }

                        out.printf("typed \"%s\"", text);
                        break;
                    }
                    default:
                        throw a.bad("gui action", action);
                }

                out.line("screen: " + describeScreen(h.mc.screen));
                return null;
            });
        r.add("mouse", "<x> <y> [px] | off",
            "Put the GUI mouse pointer somewhere without clicking, for hover highlights and item tooltips; 'off' gives it back to the real mouse.",
            (h, a, out) -> {
                if (a.accept("off")) {
                    a.end();
                    h.mouseOverride = false;
                    return null;
                }

                boolean px = a.flag("px");
                int[] p = guiPoint(h, a, px);
                a.end();
                h.mouseOverride = true;
                h.mouseX = p[0];
                h.mouseY = p[1];
                out.printf("mouse at %d %d (GUI)", p[0], p[1]);
                return null;
            });
        r.add("say", "<text>", "Show a line in the chat area, as a message from the game would (single-player chat sends nothing).", (h, a, out) -> {
            String text = a.rest();
            h.level();
            h.mc.gui.addMessage(text);
            return null;
        });
    }

    static Button findButton(Screen screen, String which) {
        Button byLabel = null;
        for (Button b : screen.getButtons()) {
            if (Integer.toString(b.id).equals(which)) {
                return b;
            }

            if (b.msg != null && b.msg.equalsIgnoreCase(which)) {
                byLabel = b;
            }
        }

        if (byLabel == null) {
            for (Button b : screen.getButtons()) {
                if (b.msg != null && b.msg.toLowerCase(Locale.ROOT).contains(which.toLowerCase(Locale.ROOT))) {
                    if (byLabel != null) {
                        throw new HarnessException("More than one button matches '" + which + "'; use its id ('screen' lists them)");
                    }

                    byLabel = b;
                }
            }
        }

        if (byLabel == null) {
            throw new HarnessException("No button '" + which + "' on " + describeScreen(screen) + " ('screen' lists them)");
        }

        return byLabel;
    }

    private static void open(TestHarness h, Args a, Reply out) {
        String name = Registries.key(a.next("screen"));
        Screen parent = h.mc.screen;
        Screen screen;
        switch (name) {
            case "inventory":
                screen = new InventoryScreen(h.player());
                break;
            case "chat":
                h.level();
                screen = new ChatScreen();
                break;
            case "effects":
                h.level();
                screen = new EffectsScreen();
                break;
            case "pause":
            case "menu":
                h.level();
                screen = new PauseScreen();
                break;
            case "options":
                screen = new OptionsScreen(parent, h.mc.options);
                break;
            case "video":
            case "videosettings":
                screen = new VideoSettingsScreen(parent, h.mc.options);
                break;
            case "controls":
                screen = new ControlsScreen(parent, h.mc.options);
                break;
            case "achievements":
                screen = new AchievementScreen(h.mc.stats);
                break;
            case "stats":
            case "statistics":
                screen = new StatisticsScreen(parent, h.mc.stats);
                break;
            case "death":
                h.player();
                screen = new DeathScreen();
                break;
            case "sleep":
            case "bed":
            case "inbed":
                h.player();
                screen = new InBedScreen();
                break;
            case "title":
                screen = new TitleScreen();
                break;
            case "selectworld":
            case "worlds":
                screen = new SelectWorldScreen(parent);
                break;
            case "createworld":
                screen = new CreateWorldScreen(parent);
                break;
            case "multiplayer":
                screen = new JoinMultiplayerScreen(parent);
                break;
            case "crafting":
            case "workbench":
            case "chest":
            case "furnace":
            case "dispenser":
            case "sign": {
                int[] p = a.nextBlockPos();
                a.end();
                openForBlock(h, name, p[0], p[1], p[2]);
                return;
            }
            default:
                throw new HarnessException("Unknown screen '" + name + "'; screens: " + SCREENS);
        }

        a.end();
        h.mc.setScreen(screen);
    }

    /** Opens a block's screen the way the game does when the player uses the block. */
    private static void openForBlock(TestHarness h, String name, int x, int y, int z) {
        Level level = h.level();
        LocalPlayer player = h.player();
        int id = level.getTile(x, y, z);
        Tile expected;
        switch (name) {
            case "chest":
                expected = Tile.chest;
                break;
            case "furnace":
                expected = id == Tile.furnace_lit.id ? Tile.furnace_lit : Tile.furnace;
                break;
            case "dispenser":
                expected = Tile.dispenser;
                break;
            case "sign": {
                TileEntity te = level.getTileEntity(x, y, z);
                if (!(te instanceof SignTileEntity)) {
                    throw new HarnessException("There is no sign at " + x + " " + y + " " + z);
                }

                player.openTextEdit((SignTileEntity)te);
                return;
            }
            default:
                expected = Tile.workBench;
                break;
        }

        if (id != expected.id) {
            throw new HarnessException("The block at " + x + " " + y + " " + z + " is " + BlockCommands.describeShort(level, x, y, z) + ", not a " + name);
        }

        if (!expected.use(level, x, y, z, player) || h.mc.screen == null) {
            throw new HarnessException("Using the " + name + " did not open a screen (is it blocked from above?)");
        }
    }

    /** The harness's name for a screen (its main 'screen open' name), or null for screens 'screen open' does not open. */
    static String screenName(Screen screen) {
        if (screen != null) {
            String type = screen.getClass().getSimpleName();
            for (String[] names : SCREEN_NAMES) {
                if (names[0].equals(type)) {
                    return names[1];
                }
            }
        }

        return null;
    }

    /** A screen as output shows it: "none", "chest (ContainerScreen)", or just the class name when it has no harness name. */
    static String describeScreen(Screen screen) {
        if (screen == null) {
            return "none";
        }

        String name = screenName(screen);
        String type = screen.getClass().getSimpleName();
        return name != null ? name + " (" + type + ")" : type;
    }

    /** Whether the open screen is the one named: by any name 'screen open' takes for it, or by its class name ("none" for no screen). */
    static boolean isScreen(Screen screen, String name) {
        if (screen == null) {
            return name.equalsIgnoreCase("none");
        }

        String type = screen.getClass().getSimpleName();
        if (type.equalsIgnoreCase(name) || type.equalsIgnoreCase(name + "Screen")) {
            return true;
        }

        for (String[] names : SCREEN_NAMES) {
            if (names[0].equals(type)) {
                for (int i = 1; i < names.length; i++) {
                    if (names[i].equalsIgnoreCase(name)) {
                        return true;
                    }
                }
            }
        }

        return false;
    }

    static void info(TestHarness h, Reply out, boolean allSlots) {
        Screen screen = h.mc.screen;
        ScreenSizeCalculator size = guiSize(h);
        if (screen == null) {
            out.printf("screen: none (GUI %dx%d at scale %d)", size.getWidth(), size.getHeight(), size.scale);
            return;
        }

        out.printf(
            "screen: %s, GUI %dx%d at scale %d (1 GUI unit = %d pixels), pauses game %s",
            describeScreen(screen),
            screen.width,
            screen.height,
            size.scale,
            size.scale,
            screen.isPauseScreen()
        );
        if (h.mouseOverride) {
            out.printf("  mouse at %d %d", h.mouseX, h.mouseY);
        }

        for (Button b : screen.getButtons()) {
            out.printf(
                "  button %d \"%s\" at %d %d size %dx%d (centre %d %d)%s%s",
                b.id,
                b.msg,
                b.x,
                b.y,
                b.getWidth(),
                b.getHeight(),
                b.x + b.getWidth() / 2,
                b.y + b.getHeight() / 2,
                b.active ? "" : " disabled",
                b.visible ? "" : " hidden"
            );
        }

        if (screen instanceof ChatScreen) {
            out.line("  text \"" + ((ChatScreen)screen).getMessage() + "\"");
        }

        if (screen instanceof AbstractContainerScreen) {
            AbstractContainerScreen cs = (AbstractContainerScreen)screen;
            out.printf("  container %s #%d, image at %d %d", cs.menu.getClass().getSimpleName(), cs.menu.containerId, cs.getLeftPos(), cs.getTopPos());
            int empty = 0;
            for (Slot slot : cs.menu.slots) {
                if (slot.getItem() == null && !allSlots) {
                    empty++;
                    continue;
                }

                out.printf(
                    "  slot %d at %d %d (centre %d %d): %s",
                    slot.index,
                    cs.getLeftPos() + slot.x,
                    cs.getTopPos() + slot.y,
                    cs.getLeftPos() + slot.x + 8,
                    cs.getTopPos() + slot.y + 8,
                    Registries.itemName(slot.getItem())
                );
            }

            if (empty > 0) {
                out.printf("  (%d empty slots not shown; 'screen info all' lists them)", empty);
            }

            if (h.mc.player != null && h.mc.player.inventory.getCarried() != null) {
                out.line("  cursor holds " + Registries.itemName(h.mc.player.inventory.getCarried()));
            }
        }
    }
}
