package net.minecraft.client.harness;

import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.Locale;
import net.minecraft.client.renderer.terrain.TerrainRenderer;
import net.minecraft.world.entity.Painting;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.tile.Tile;

/** Help, variables, waiting, scripts, status and quitting. */
final class MetaCommands {
    /** The folder of the script whose line is running, for resolving relative paths in nested "run" commands. */
    static File currentScriptDir;

    private MetaCommands() {
    }

    static void register(CommandRegistry r) {
        r.group("general");
        r.add("help", "[command]", "List the commands, or show one command's usage and help.", (h, a, out) -> {
            if (a.hasNext()) {
                String name = a.next("command");
                CommandRegistry.Entry e = h.commands.get(name);
                if (e == null) {
                    throw new HarnessException("Unknown command '" + name + "'");
                }

                out.line(e.usage);
                out.line("  " + e.help);
                return null;
            }

            for (Map.Entry<String, List<CommandRegistry.Entry>> group : h.commands.groups().entrySet()) {
                out.line("[" + group.getKey() + "]");
                for (CommandRegistry.Entry e : group.getValue()) {
                    out.line("  " + e.usage);
                    out.line("      " + e.help);
                }
            }

            out.line("Coordinates accept ~ and ~n (relative to the origin). $name inserts a variable; $last is the last spawned entity.");
            return null;
        });
        r.add("echo", "<text...>", "Print text (variables are substituted).", (h, a, out) -> {
            out.line(a.rest());
            return null;
        });
        r.add("set", "<name> <value...>", "Set a variable, used later as $name.", (h, a, out) -> {
            String name = a.next("name");
            if (!name.matches("[A-Za-z_][A-Za-z0-9_]*")) {
                throw a.bad("variable name", name);
            }

            h.setVariable(name, a.rest());
            return null;
        });
        r.add("vars", "", "List the variables.", (h, a, out) -> {
            a.end();
            for (Map.Entry<String, String> e : new TreeMap<>(h.variables()).entrySet()) {
                out.line(e.getKey() + " = " + e.getValue());
            }

            out.line("(also $px $py $pz: the player's feet block; $ox $oy $oz: the origin)");
            return null;
        });
        r.add("origin", "[here | <x> <y> <z>]", "Show or set the point that ~ coordinates are relative to; 'here' is the player's feet.", (h, a, out) -> {
            if (a.accept("here")) {
                h.player();
                h.setOriginToPlayer();
            } else if (a.hasNext()) {
                int[] p = a.nextBlockPos();
                h.setOrigin(p[0], p[1], p[2]);
            }

            a.end();
            int[] o = h.getOrigin();
            out.printf("origin %d %d %d", o[0], o[1], o[2]);
            return null;
        });
        r.add("wait", "<ticks>", "Let the game run for a number of ticks (20 per second).", (h, a, out) -> {
            int n = a.nextInt("ticks");
            a.end();
            final long until = h.ticks + n;
            return (hh, o) -> hh.ticks >= until;
        });
        r.add("waitframes", "<frames>", "Let the game render a number of frames.", (h, a, out) -> {
            int n = a.nextInt("frames");
            a.end();
            final long until = h.frames + n;
            return new HarnessCommand.Pending() {
                public boolean poll(TestHarness hh, Reply o) {
                    return hh.frames >= until;
                }

                public boolean busy() {
                    return true;
                }
            };
        });
        r.add("sleep", "<milliseconds>", "Wait for real time to pass, whatever the game is doing.", (h, a, out) -> {
            int ms = a.nextInt("milliseconds");
            a.end();
            final long until = System.currentTimeMillis() + ms;
            return (hh, o) -> System.currentTimeMillis() >= until;
        });
        r.add("run", "<script>", "Run a script file: one command per line, # comments, 'include <file>' inlines another script. Fails if any line fails.", (h, a, out) -> {
            String path = a.next("script");
            a.end();
            File file = new File(path);
            if (!file.isAbsolute() && currentScriptDir != null) {
                file = new File(currentScriptDir, path);
            }

            List<ScriptPending.Line> lines = new ArrayList<>();
            load(file.getAbsoluteFile(), lines, 0);
            return new ScriptPending(file.getAbsoluteFile(), lines, h.config.failFast);
        });
        r.add("reset", "",
            "Start over as the harness started: a fresh world, the camera on the player, the default view, options and render size, "
                + "time of day noon and held, clear weather, nothing frozen, pinned or held down, and only the built-in variables. "
                + "Begin each suite with it so suites do not depend on each other.",
            (h, a, out) -> {
                a.end();
                h.reset();
                out.line("reset: world " + (h.mc.level != null ? h.getVariable("world") : "none (title screen)") + ", origin "
                    + h.getOrigin()[0] + " " + h.getOrigin()[1] + " " + h.getOrigin()[2]);
                return null;
            });
        r.add("status", "", "Frame and tick counters, render size, world, screen, camera and pending chunk work.", (h, a, out) -> {
            a.end();
            out.printf("frames %d, ticks %d, %s", h.frames, h.ticks, h.mc.fpsString);
            out.printf("render %dx%d %s", h.mc.width, h.mc.height, h.isOffscreen() ? "offscreen" : "in a window");
            out.line("screen " + GuiCommands.describeScreen(h.mc.screen));
            if (h.mc.level != null) {
                out.printf(
                    "world %s, time %d%s, %d entities, %d dirty chunks (%d in view), %d light updates queued",
                    h.mc.level.getLevelData().getLevelName(),
                    h.getDayTime(),
                    h.timeFrozen ? " (frozen)" : "",
                    h.mc.level.entities.size(),
                    h.mc.levelRenderer.countDirtyChunks(false),
                    h.mc.levelRenderer.countDirtyChunks(true),
                    h.mc.level.getPendingLightUpdates()
                );
                out.line("world ticking " + (h.worldFrozen ? "frozen" : "on") + ", mob spawning " + (h.mobSpawning ? "on" : "off"));
                out.line("camera " + (h.isCameraDetached() ? "free" : "player"));
            } else {
                out.line("no world loaded");
            }

            out.printf("chunk updates this second: %d", TerrainRenderer.updates);
            return null;
        });
        r.add("list", "<blocks|items|entities|mobs|paintings|screens|commands>", "List the names the other commands accept.", (h, a, out) -> {
            String what = a.next("what").toLowerCase(Locale.ROOT);
            a.end();
            int n = 0;
            switch (what) {
                case "blocks":
                    for (int id = 1; id < 256; id++) {
                        if (Tile.tiles[id] != null) {
                            out.printf("%3d %s", id, Registries.blockName(id));
                            n++;
                        }
                    }

                    break;
                case "items":
                    for (int id = 256; id < Item.items.length; id++) {
                        if (Item.items[id] != null) {
                            out.printf("%4d %s", id, Registries.itemTypeName(new ItemInstance(id, 1, 0)));
                            n++;
                        }
                    }

                    out.line("(every block is an item too, by its block name)");
                    break;
                case "entities":
                    for (String type : Registries.entityTypes()) {
                        out.line(type);
                        n++;
                    }

                    break;
                case "mobs":
                    for (String type : Registries.mobTypes()) {
                        out.line(type);
                        n++;
                    }

                    break;
                case "paintings":
                case "motives":
                    for (Painting.Motive m : Painting.Motive.values()) {
                        out.printf("%s (%dx%d blocks)", m.name, m.w / 16, m.h / 16);
                        n++;
                    }

                    break;
                case "screens":
                    out.line(GuiCommands.SCREENS);
                    return null;
                case "commands":
                    for (List<CommandRegistry.Entry> group : h.commands.groups().values()) {
                        for (CommandRegistry.Entry e : group) {
                            out.line(e.name);
                            n++;
                        }
                    }

                    break;
                default:
                    throw a.bad("list (blocks, items, entities, mobs, paintings, screens or commands)", what);
            }

            out.printf("%d %s", n, what);
            return null;
        });
        r.add("quit|exit", "[exit-code]", "Stop the game (saving the world) and exit with the code, default 0.", (h, a, out) -> {
            int code = a.hasNext() ? a.nextInt("exit-code") : 0;
            a.end();
            h.setExitCode(code);
            h.mc.stop();
            return null;
        });
    }

    private static void load(File file, List<ScriptPending.Line> lines, int depth) throws IOException {
        if (depth > 16) {
            throw new HarnessException("Scripts include each other too deeply at " + file);
        }

        if (!file.isFile()) {
            throw new HarnessException("No script at " + file);
        }

        List<String> text = Files.readAllLines(file.toPath(), StandardCharsets.UTF_8);
        for (int i = 0; i < text.size(); i++) {
            String line = text.get(i).trim();
            if (line.isEmpty() || line.startsWith("#")) {
                continue;
            }

            if (line.startsWith("include ")) {
                String path = line.substring("include ".length()).trim();
                if (path.length() >= 2 && path.startsWith("\"") && path.endsWith("\"")) {
                    path = path.substring(1, path.length() - 1);
                }

                File included = new File(path);
                if (!included.isAbsolute()) {
                    included = new File(file.getParentFile(), path);
                }

                load(included.getAbsoluteFile(), lines, depth + 1);
            } else {
                lines.add(new ScriptPending.Line(file, i + 1, line));
            }
        }
    }
}
