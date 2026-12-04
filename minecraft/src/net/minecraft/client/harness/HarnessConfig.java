package net.minecraft.client.harness;

import java.io.File;
import java.util.ArrayList;
import java.util.List;
import net.minecraft.world.level.levelgen.FlatLevelSource;

/** How the harness was launched; see {@link #USAGE}. */
public final class HarnessConfig {
    public static final String USAGE = String.join(
        "\n",
        "Usage: java ... net.minecraft.client.harness.HarnessMain [options]",
        "",
        "  --dir <path>          game directory: saves, options.txt, screenshots (default: harness-run)",
        "  --out <path>          where screenshots and reports go (default: <dir>/screenshots)",
        "  --port <n>            listen for commands on 127.0.0.1:<n>, 0 for none (default: 25599)",
        "  --script <file>       run a command script; may be given more than once",
        "  --keep-open           stay running after the scripts (default: exit with their result)",
        "  --fail-fast           stop a script at its first failed command",
        "  --size <w>x<h>        render size in pixels (default: 854x480)",
        "  --window <mode>       hidden (default; offscreen rendering, no window) or visible",
        "  --world <name>        world to create at startup (default: harness)",
        "  --seed <n>            world seed (default: 0)",
        "  --terrain <kind>      flat (default) or normal",
        "  --flat-layers <spec>  flat layers bottom-up, e.g. 1*7,59*1,3*3,1*2 (the default)",
        "  --keep-world          load the world if it exists instead of starting it fresh",
        "  --keep-options        keep options.txt from the last run (default: start from the game's defaults, so runs look alike)",
        "  --no-world            start at the title screen",
        "  --fps <n>             frame rate while idle (default: 60)",
        "  --timeout <seconds>   kill the game if it runs longer (default: none)",
        "  --user <name>         player name (default: Tester)"
    );

    public File gameDir = new File("harness-run");
    public File outDir;
    public int port = 25599;
    public final List<File> scripts = new ArrayList<>();
    public boolean keepOpen = false;
    public boolean failFast = false;
    public int width = 854;
    public int height = 480;
    public boolean visible = false;
    public String worldName = "harness";
    public long seed = 0L;
    public boolean flat = true;
    public String flatLayers = FlatLevelSource.DEFAULT_LAYERS;
    public boolean keepWorld = false;
    public boolean keepOptions = false;
    public boolean createWorld = true;
    public int idleFps = 60;
    public int timeoutSeconds = 0;
    public String userName = "Tester";

    public static HarnessConfig parse(String[] args) {
        HarnessConfig c = new HarnessConfig();
        for (int i = 0; i < args.length; i++) {
            String a = args[i];
            switch (a) {
                case "--dir":
                    c.gameDir = new File(value(args, ++i, a));
                    break;
                case "--out":
                    c.outDir = new File(value(args, ++i, a));
                    break;
                case "--port":
                    c.port = intValue(args, ++i, a);
                    break;
                case "--script":
                    c.scripts.add(new File(value(args, ++i, a)));
                    break;
                case "--keep-open":
                    c.keepOpen = true;
                    break;
                case "--fail-fast":
                    c.failFast = true;
                    break;
                case "--size": {
                    String size = value(args, ++i, a);
                    String[] parts = size.toLowerCase().split("x");
                    if (parts.length != 2) {
                        throw new IllegalArgumentException("--size wants <w>x<h>, not " + size);
                    }

                    c.width = Integer.parseInt(parts[0]);
                    c.height = Integer.parseInt(parts[1]);
                    if (c.width < 16 || c.height < 16 || c.width > 8192 || c.height > 8192) {
                        throw new IllegalArgumentException("--size must be between 16 and 8192 on each side");
                    }

                    break;
                }
                case "--window": {
                    String mode = value(args, ++i, a);
                    if (mode.equals("hidden")) {
                        c.visible = false;
                    } else if (mode.equals("visible")) {
                        c.visible = true;
                    } else {
                        throw new IllegalArgumentException("--window is hidden or visible, not " + mode);
                    }

                    break;
                }
                case "--world":
                    c.worldName = value(args, ++i, a);
                    break;
                case "--seed":
                    c.seed = Long.parseLong(value(args, ++i, a));
                    break;
                case "--terrain": {
                    String kind = value(args, ++i, a);
                    if (kind.equals("flat")) {
                        c.flat = true;
                    } else if (kind.equals("normal")) {
                        c.flat = false;
                    } else {
                        throw new IllegalArgumentException("--terrain is flat or normal, not " + kind);
                    }

                    break;
                }
                case "--flat-layers":
                    c.flatLayers = value(args, ++i, a);
                    break;
                case "--keep-world":
                    c.keepWorld = true;
                    break;
                case "--keep-options":
                    c.keepOptions = true;
                    break;
                case "--no-world":
                    c.createWorld = false;
                    break;
                case "--fps":
                    c.idleFps = Math.max(1, intValue(args, ++i, a));
                    break;
                case "--timeout":
                    c.timeoutSeconds = intValue(args, ++i, a);
                    break;
                case "--user":
                    c.userName = value(args, ++i, a);
                    break;
                case "--help":
                case "-h":
                    throw new IllegalArgumentException("");
                default:
                    throw new IllegalArgumentException("Unknown option " + a);
            }
        }

        if (c.outDir == null) {
            c.outDir = new File(c.gameDir, "screenshots");
        }

        return c;
    }

    private static String value(String[] args, int i, String option) {
        if (i >= args.length) {
            throw new IllegalArgumentException(option + " needs a value");
        }

        return args[i];
    }

    private static int intValue(String[] args, int i, String option) {
        String v = value(args, i, option);
        try {
            return Integer.parseInt(v);
        } catch (NumberFormatException e) {
            throw new IllegalArgumentException(option + " needs a whole number, not " + v);
        }
    }
}
