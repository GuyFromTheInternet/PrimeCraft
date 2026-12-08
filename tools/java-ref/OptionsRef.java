import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.PrintStream;
import java.lang.reflect.Field;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Options;
import net.minecraft.client.locale.Language;

/**
 * Prints reference data for the options parity test (crates/client/tests/options_parity.rs): options.txt as the Java
 * game reads and writes it, and the options screens' button texts, from the Java game's classes.
 *
 *   JAVA="C:/Program Files/Java/jdk-25/bin/java.exe"
 *   CP="D:/Downoloads/MinecraftMod/minecraft/bin;D:/Downoloads/MinecraftMod/minecraft/jars/deobfuscated.jar"
 *   "$JAVA" -Duser.language=en -Duser.country=US -cp "$CP" tools/java-ref/OptionsRef.java target/optionsref | gzip -9n > crates/client/tests/data/options.txt.gz.new
 *
 * (then rename the .new file over the old one). The argument is a scratch folder for the files Java writes. Java ends
 * each line it writes with the machine's line separator, "\r\n" on Windows, where the data was made.
 *
 * Lines, tab-separated, with \t, \n, \r and \\ escaped:
 *   load <name> <the file read> <the file save() wrote after load()> <the language after> <skipped lines, joined by \n>
 *   step <op> <option> <value> <the file save() wrote> <getMessage of every option, English, joined by \n> <Russian>
 *   key <i> <key> <getKeyDescription en> <getKeyMessage en> <getKeyDescription ru> <getKeyMessage ru>
 *   float <text> <Float.floatToRawIntBits(Float.parseFloat(text)) or "!">
 *
 * Options with no Minecraft: set and toggle of the options that call into the game (music, sound, anaglyph, graphics,
 * smooth lighting, anisotropic filtering) throw a NullPointerException after the field has changed, which is caught;
 * their save is then done here.
 */
public class OptionsRef {
    static PrintStream out;
    static File scratch;

    public static void main(String[] args) throws Exception {
        out = new PrintStream(new java.io.FileOutputStream(java.io.FileDescriptor.out), true, StandardCharsets.UTF_8);
        scratch = new File(args[0]);
        scratch.mkdirs();
        Language language = Language.getInstance();

        // Files the Java game wrote: its own defaults, a spread of odd values, and the Java game's own options.txt.
        Options defaults = fresh();
        defaults.save();
        load("defaults", read(file(defaults)));

        Options odd = fresh();
        odd.music = 0.1F;
        odd.sound = 1.0F / 3.0F;
        odd.sensitivity = 0.123456789F;
        odd.gamma = 1.0E-5F;
        odd.chunkFade = 1.95F;
        odd.invertYMouse = true;
        odd.viewDistance = 3;
        odd.guiScale = 2;
        odd.bobView = false;
        odd.anaglyph3d = true;
        odd.fpsLimit = 2;
        odd.difficulty = 0;
        odd.fancyGraphics = false;
        odd.ambientOcclusion = false;
        odd.bloom = false;
        odd.anisotropy = 3;
        odd.lightPollution = 9;
        odd.vsync = false;
        odd.skin = "My pack.zip";
        odd.lastMpIp = "example.org_25565";
        odd.language = "ru_RU";
        odd.keyMappings[0].key = 265;
        odd.keyMappings[10].key = 999;
        odd.save();
        load("odd", read(file(odd)));

        Options extremes = fresh();
        extremes.music = Float.MAX_VALUE;
        extremes.sound = Float.MIN_VALUE;
        extremes.sensitivity = -0.0F;
        extremes.gamma = Float.NaN;
        extremes.chunkFade = Float.POSITIVE_INFINITY;
        extremes.viewDistance = -7;
        extremes.difficulty = 123456;
        extremes.save();
        load("extremes", read(file(extremes)));

        load("java-game", read(new File("D:/Downoloads/MinecraftMod/minecraft/game/options.txt")));
        load("empty", "");
        load("hand-edited", String.join("\n",
            "music:true", "sound:false", "mouseSensitivity: 0.25 ", "gamma:5", "chunkFade:0.33", "anisotropy:9",
            "lightPollution:0", "viewDistance:7", "difficulty:-1", "guiScale:12", "fpsLimit:5",
            "lastServer:example.org:25565", "skin:", "lang:xx_XX", "key_key.jump:abc", "key_key.left:-1",
            "key_key.forward:17", "key_key.back:200", "keyCodes:glfw", "key_key.sneak:9999", "key_key.drop:-1",
            "key_key.chat:84", "::", "", ":x", "music", "invertYMouse:TRUE", "bobView:true:",
            "\u00e9t\u00e9:1", "enableVsync:false\rao:false\r\nbloom:false", "mouseSensitivity:0x1.8p-1",
            "music:1e-3f", "sound:+.5", "gamma:1_000", "music:1:2", "fancyGraphics", "key_key.fog:+70",
            "anaglyph3d:true", "chunkFade:NaN"));
        load("crlf-russian", "lang:ru_RU\r\nmusic:0.5\r\nlastServer:\r\nskin:pack.zip\r\n");
        load("old-keys", "key_key.forward:200\nkey_key.jump:0\nkey_key.sneak:54\nkey_key.inventory:156\nkey_key.chat:999\n");

        // Buttons: set and toggle from the defaults, with every button's text after each.
        Options o = fresh();
        step(o, "start", null, 0);
        float[] slides = {0.0F, 1.0F, 0.37F, 0.5F, 0.999F, 0.001F};
        for (Options.Option option : new Options.Option[]{Options.Option.SENSITIVITY, Options.Option.GAMMA, Options.Option.MUSIC, Options.Option.SOUND}) {
            for (float v : slides) {
                step(o, "set", option, v);
            }
        }
        for (float v : new float[]{0.0F, 0.5F, 0.94F, 1.0F, 1.5F, -1.0F, 0.0624F, 0.0625F}) {
            step(o, "set", Options.Option.LIGHT_POLLUTION, v);
        }
        for (float v : new float[]{0.0F, 0.013F, 0.0125F, 0.4F, 0.51F, 1.0F, 2.0F, 0.0F}) {
            step(o, "set", Options.Option.CHUNK_FADE, v);
        }
        for (Options.Option option : Options.Option.values()) {
            if (option.isProgress()) {
                continue;
            }
            for (int i = 0; i < 5; i++) {
                step(o, "toggle", option, 1);
            }
            for (int i = 0; i < 2; i++) {
                step(o, "toggle", option, -1);
            }
        }

        // Key names: each binding with a key that has a Russian name, one without, and unnamed codes.
        int[] keys = {32, 265, 87, 340, 294, 999, -1, 0};
        for (int i = 0; i < o.keyMappings.length; i++) {
            o.keyMappings[i].key = keys[i % keys.length];
            language.setLanguage("en_US");
            String descEn = o.getKeyDescription(i);
            String msgEn = o.getKeyMessage(i);
            language.setLanguage("ru_RU");
            print("key", "" + i, "" + o.keyMappings[i].key, descEn, msgEn, o.getKeyDescription(i), o.getKeyMessage(i));
            language.setLanguage("en_US");
        }

        for (String s : new String[]{"0.5", " 1 ", "+.5", "-1e2D", "1E39", "1e-46", "0x1.8p1", "0x.8P-149", "0x1p-149",
                "0x1.fffffep127", "0x1.ffffffp127", "0x1.000001p0", "0x1.0000011p0", "0x1.000003p0", "0x0.000002p-126",
                "NaN", "-Infinity", "+NaN", "", "1e", ".", "e1", "1x", "1ff", "inf", "nan", "0x1", "0x", "1 2", "true",
                "3.4028235E38", "3.4028236E38", "1.17549435E-38", "1.4E-45", "7.0E-46", "7.1E-46", "0.1", "1.0000001",
                "16777217", "1e-0", "00012.5000", "-0", "\t\n7\u0000", "\u00a01", "0X1P0f", "1.e3", ".5e-1d"}) {
            String bits;
            try {
                bits = "" + Float.floatToRawIntBits(Float.parseFloat(s));
            } catch (NumberFormatException e) {
                bits = "!";
            }
            print("float", s, bits);
        }
    }

    static Options fresh() throws Exception {
        Options o = new Options();
        Field f = Options.class.getDeclaredField("optionsFile");
        f.setAccessible(true);
        f.set(o, new File(scratch, "options.txt"));
        return o;
    }

    static File file(Options o) throws Exception {
        Field f = Options.class.getDeclaredField("optionsFile");
        f.setAccessible(true);
        return (File) f.get(o);
    }

    static String read(File file) throws Exception {
        return new String(Files.readAllBytes(file.toPath()), StandardCharsets.UTF_8);
    }

    /** load() of a file holding `text`, then save(); what it wrote, the language and the lines it skipped. */
    static void load(String name, String text) throws Exception {
        Options o = fresh();
        Files.write(file(o).toPath(), text.getBytes(StandardCharsets.UTF_8));
        PrintStream stdout = System.out;
        ByteArrayOutputStream said = new ByteArrayOutputStream();
        System.setOut(new PrintStream(said, true, StandardCharsets.UTF_8));
        try {
            o.load();
        } finally {
            System.setOut(stdout);
        }
        StringBuilder skipped = new StringBuilder();
        for (String line : said.toString(StandardCharsets.UTF_8).split("\r?\n")) {
            if (line.startsWith("Skipping bad option: ")) {
                skipped.append(skipped.length() > 0 ? "\n" : "").append(line.substring("Skipping bad option: ".length()));
            }
        }
        o.save();
        print("load", name, text, read(file(o)), Language.getInstance().getLanguage(), skipped.toString());
        Language.getInstance().setLanguage("en_US");
    }

    static void step(Options o, String op, Options.Option option, float value) throws Exception {
        try {
            if (op.equals("set")) {
                o.set(option, value);
            } else if (op.equals("toggle")) {
                o.toggle(option, (int) value);
            }
        } catch (NullPointerException e) {
            // The call into the game, after the field changed.
        }
        o.save();
        Language language = Language.getInstance();
        StringBuilder en = new StringBuilder();
        StringBuilder ru = new StringBuilder();
        for (Options.Option item : Options.Option.values()) {
            language.setLanguage("en_US");
            en.append(en.length() > 0 ? "\n" : "").append(o.getMessage(item));
            language.setLanguage("ru_RU");
            ru.append(ru.length() > 0 ? "\n" : "").append(o.getMessage(item));
        }
        language.setLanguage("en_US");
        print("step", op, option == null ? "-" : option.name(), op.equals("set") ? "" + Float.floatToRawIntBits(value) : "" + (int) value,
            read(file(o)), en.toString(), ru.toString());
    }

    static void print(String... fields) {
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < fields.length; i++) {
            if (i > 0) {
                sb.append('\t');
            }
            sb.append(fields[i].replace("\\", "\\\\").replace("\t", "\\t").replace("\n", "\\n").replace("\r", "\\r"));
        }
        out.print(sb.append('\n'));
    }
}
