package net.minecraft.client.harness;

import java.util.Locale;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.gamemode.CreativeMode;
import net.minecraft.client.gamemode.SurvivalMode;
import net.minecraft.client.platform.Keyboard;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.world.item.ItemInstance;
import org.lwjgl.glfw.GLFW;

/** The local player: position, facing, inventory, movement keys and mouse buttons. */
final class PlayerCommands {
    static final String[] ARMOR_SLOTS = {"feet", "legs", "chest", "head"};

    private PlayerCommands() {
    }

    /** A key code from an LWJGL key name (W, SPACE, LSHIFT, ESCAPE, RETURN...), a number, or a control name (forward, jump...). */
    static int keyCode(TestHarness h, String name) {
        for (KeyMapping mapping : h.mc.options.keyMappings) {
            String control = mapping.name.substring(mapping.name.indexOf('.') + 1);
            if (control.equalsIgnoreCase(name)) {
                return mapping.key;
            }
        }

        switch (name.toLowerCase(Locale.ROOT)) {
            case "back":
            case "backward":
                return h.mc.options.keyDown.key;
            case "enter":
                return GLFW.GLFW_KEY_ENTER;
            case "esc":
                return GLFW.GLFW_KEY_ESCAPE;
            case "backspace":
                return GLFW.GLFW_KEY_BACKSPACE;
            case "shift":
                return GLFW.GLFW_KEY_LEFT_SHIFT;
            default:
                break;
        }

        int code = Keyboard.getKeyIndex(name.toUpperCase(Locale.ROOT));
        if (code == Keyboard.KEY_NONE) {
            try {
                code = Integer.parseInt(name);
            } catch (NumberFormatException e) {
                throw new HarnessException("Unknown key '" + name + "'; use a key name such as W, SPACE, LSHIFT or ESCAPE, or forward/back/left/right/jump/sneak");
            }
        }

        return code;
    }

    static void register(CommandRegistry r) {
        r.group("player");
        r.add("player", "", "The player's position, facing, health, held item, armour and state.", (h, a, out) -> {
            a.end();
            LocalPlayer p = h.player();
            EntityCommands.info(h, p, out);
            out.printf(
                "  dimension %d, selected slot %d, game mode %s, in wall %s, in water %s",
                p.dimension,
                p.inventory.selected,
                h.mc.gameMode.getClass().getSimpleName(),
                p.isInWall(),
                p.isInWater()
            );
            for (int i = 3; i >= 0; i--) {
                if (p.inventory.armor[i] != null) {
                    out.line("  " + ARMOR_SLOTS[i] + ": " + Registries.itemName(p.inventory.armor[i]));
                }
            }

            return null;
        });
        r.add("tp", "<x> <y>|ground <z> [yaw] [pitch]", "Move the player so its feet are at x y z, optionally facing yaw/pitch (degrees; yaw 0 is south, pitch 90 straight down). "
                + "'ground' for y stands it on the top solid block there (a fixed place to start from in a world whose spawn the game picks at random).",
            (h, a, out) -> {
                double x = a.nextCoord(0);
                boolean ground = a.accept("ground");
                double y = ground ? 0.0 : a.nextCoord(1);
                double z = a.nextCoord(2);
                if (ground) {
                    y = h.level().getTopSolidBlock(util.Mth.floor(x), util.Mth.floor(z));
                }

                double[] pos = {x, y, z};
                LocalPlayer p = h.player();
                float yaw = a.hasNext() ? a.nextFloat("yaw") : p.yRot;
                float pitch = a.hasNext() ? a.nextFloat("pitch") : p.xRot;
                a.end();
                TestHarness.teleport(p, pos[0], pos[1], pos[2], yaw, pitch);
                h.repin(p);
                out.line(TestHarness.describe(p));
                return null;
            });
        r.add("look", "<yaw> <pitch>", "Turn the player.", (h, a, out) -> {
            float yaw = a.nextFloat("yaw");
            float pitch = a.nextFloat("pitch");
            a.end();
            LocalPlayer p = h.player();
            EntityCommands.rotate(p, yaw, pitch);
            h.repin(p);
            out.line(TestHarness.describe(p));
            return null;
        });
        r.add("lookat", "<x> <y> <z>", "Turn the player's eyes towards a point (block centres are .5).", (h, a, out) -> {
            double[] t = a.nextPos();
            a.end();
            LocalPlayer p = h.player();
            float[] angles = TestHarness.lookAngles(p.x, p.y, p.z, t[0], t[1], t[2]);
            EntityCommands.rotate(p, angles[0], angles[1]);
            h.repin(p);
            out.line(TestHarness.describe(p));
            return null;
        });
        r.add("give", "<item>[:data] [count]", "Add items to the inventory the way picking them up does.", (h, a, out) -> {
            String spec = a.next("item");
            int count = a.hasNext() ? a.nextInt("count") : 1;
            a.end();
            LocalPlayer p = h.player();
            ItemInstance item = Registries.parseItem(spec, count);
            String name = Registries.itemName(item);
            boolean all = p.inventory.add(item);
            out.line((all ? "gave " : "inventory full; gave part of ") + name);
            return null;
        });
        r.add("hold", "<item>[:data] [count] | none", "Put an item stack in the selected hotbar slot, replacing what was there.", (h, a, out) -> {
            String spec = a.next("item");
            LocalPlayer p = h.player();
            ItemInstance item = null;
            if (!spec.equalsIgnoreCase("none")) {
                item = Registries.parseItem(spec, a.hasNext() ? a.nextInt("count") : 1);
            }

            a.end();
            p.inventory.items[p.inventory.selected] = item;
            out.printf("slot %d: %s", p.inventory.selected, Registries.itemName(item));
            return null;
        });
        r.add("slot", "<0-8>", "Select a hotbar slot.", (h, a, out) -> {
            int slot = a.nextInt("slot");
            a.end();
            if (slot < 0 || slot > 8) {
                throw a.bad("slot", Integer.toString(slot));
            }

            LocalPlayer p = h.player();
            p.inventory.selected = slot;
            out.printf("slot %d: %s", slot, Registries.itemName(p.inventory.getSelected()));
            return null;
        });
        r.add("inventory|inv", "", "List the inventory: slots 0-8 are the hotbar, 9-35 the rest, then armour.", (h, a, out) -> {
            a.end();
            LocalPlayer p = h.player();
            for (int i = 0; i < p.inventory.items.length; i++) {
                if (p.inventory.items[i] != null) {
                    out.printf("%2d%s %s", i, i == p.inventory.selected ? "*" : " ", Registries.itemName(p.inventory.items[i]));
                }
            }

            for (int i = 3; i >= 0; i--) {
                if (p.inventory.armor[i] != null) {
                    out.line(ARMOR_SLOTS[i] + ": " + Registries.itemName(p.inventory.armor[i]));
                }
            }

            ItemInstance carried = p.inventory.getCarried();
            if (carried != null) {
                out.line("on the cursor: " + Registries.itemName(carried));
            }

            return null;
        });
        r.add("clearinv", "", "Empty the inventory, armour and cursor.", (h, a, out) -> {
            a.end();
            LocalPlayer p = h.player();
            for (int i = 0; i < p.inventory.items.length; i++) {
                p.inventory.items[i] = null;
            }

            for (int i = 0; i < p.inventory.armor.length; i++) {
                p.inventory.armor[i] = null;
            }

            p.inventory.setCarried(null);
            return null;
        });
        r.add("armor", "<head|chest|legs|feet> <item>|none", "Put on (or take off) a piece of armour.", (h, a, out) -> {
            String slotName = a.next("slot");
            String spec = a.next("item");
            a.end();
            int slot = -1;
            for (int i = 0; i < ARMOR_SLOTS.length; i++) {
                if (ARMOR_SLOTS[i].equalsIgnoreCase(slotName)) {
                    slot = i;
                }
            }

            if (slot < 0) {
                throw a.bad("armour slot", slotName);
            }

            LocalPlayer p = h.player();
            p.inventory.armor[slot] = spec.equalsIgnoreCase("none") ? null : Registries.parseItem(spec, 1);
            out.line(ARMOR_SLOTS[slot] + ": " + Registries.itemName(p.inventory.armor[slot]));
            return null;
        });
        r.add("health", "<n>", "Set the player's health (20 is full; 0 kills).", (h, a, out) -> {
            int health = a.nextInt("health");
            a.end();
            LocalPlayer p = h.player();
            if (health <= 0) {
                EntityCommands.kill(p);
            } else {
                p.health = health;
            }

            out.printf("health %d", p.health);
            return null;
        });
        r.add("gamemode", "<survival|creative>", "Switch game mode (creative builds instantly and fills the hotbar with blocks).", (h, a, out) -> {
            String mode = a.next("mode").toLowerCase(Locale.ROOT);
            a.end();
            LocalPlayer p = h.player();
            if (mode.equals("survival")) {
                h.mc.gameMode = new SurvivalMode(h.mc);
            } else if (mode.equals("creative")) {
                h.mc.gameMode = new CreativeMode(h.mc);
            } else {
                throw a.bad("game mode", mode);
            }

            h.mc.gameMode.initLevel(h.mc.level);
            h.mc.gameMode.adjustPlayer(p);
            out.line("game mode " + h.mc.gameMode.getClass().getSimpleName());
            return null;
        });
        r.add("key", "<key> [down|up|tap <ticks>]",
            "Hold or release a movement key for the player (forward, back, left, right, jump, sneak, or a key name such as W). 'tap' holds it for a number of ticks.",
            (h, a, out) -> {
                int code = keyCode(h, a.next("key"));
                String action = a.nextOr("tap").toLowerCase(Locale.ROOT);
                final LocalPlayer p = h.player();
                switch (action) {
                    case "down":
                        a.end();
                        p.setKey(code, true);
                        return null;
                    case "up":
                        a.end();
                        p.setKey(code, false);
                        return null;
                    case "tap": {
                        int ticks = a.hasNext() ? a.nextInt("ticks") : 1;
                        a.end();
                        p.setKey(code, true);
                        final long until = h.ticks + ticks;
                        return (hh, o) -> {
                            if (hh.ticks < until) {
                                return false;
                            }

                            p.setKey(code, false);
                            o.line(TestHarness.describe(p));
                            return true;
                        };
                    }
                    default:
                        throw a.bad("key action", action);
                }
            });
        r.add("releasekeys", "", "Release every movement key.", (h, a, out) -> {
            a.end();
            h.player().releaseAllKeys();
            return null;
        });
        r.add("click", "<left|right>",
            "Click a mouse button at whatever the crosshair is on, exactly as the game handles it (attack/dig or use/place). See 'target'.", (h, a, out) -> {
                String button = a.next("button").toLowerCase(Locale.ROOT);
                a.end();
                h.player();
                if (h.mc.screen != null) {
                    throw new HarnessException("A screen is open; use 'gui click' for screens");
                }

                CameraCommands.describeTarget(h, out, "before: ");
                if (button.equals("left")) {
                    h.mc.handleMouseClick(0);
                } else if (button.equals("right")) {
                    h.mc.handleMouseClick(1);
                } else {
                    throw a.bad("button", button);
                }

                return null;
            });
        r.add("useitem", "", "Use the held item in the air (eat, throw a snowball or egg, fill a bucket, fire a bow with arrows...).", (h, a, out) -> {
            a.end();
            LocalPlayer p = h.player();
            ItemInstance item = p.inventory.getSelected();
            if (item == null) {
                throw new HarnessException("The player holds nothing");
            }

            boolean used = h.mc.gameMode.useItem(p, h.mc.level, item);
            if (used) {
                h.mc.gameRenderer.itemInHandRenderer.itemUsed();
            }

            out.line((used ? "used; now holding " : "nothing happened; holding ") + Registries.itemName(p.inventory.getSelected()));
            return null;
        });
        r.add("drop", "", "Drop one of the held item.", (h, a, out) -> {
            a.end();
            h.player().drop();
            return null;
        });
        r.add("swing", "", "Swing the player's arm.", (h, a, out) -> {
            a.end();
            h.player().swing();
            return null;
        });
        r.add("respawn", "", "Respawn the player (after death).", (h, a, out) -> {
            a.end();
            h.player().respawn();
            h.mc.setScreen(null);
            out.line(TestHarness.describe(h.player()));
            return null;
        });
    }
}
