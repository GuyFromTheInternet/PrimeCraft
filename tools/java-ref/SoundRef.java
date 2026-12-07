import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileDescriptor;
import java.io.FileOutputStream;
import java.io.PrintStream;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import org.lwjgl.openal.AL10;

/**
 * Prints reference values from the Java PrimeCraft's sound code for pc-audio's parity tests
 * (crates/audio/tests/java_parity.rs). It runs the game's real SoundRepository, SoundEngine and AudioFiles, with
 * stubs/org/lwjgl/openal/AL10.java standing in for OpenAL so that no sound device is needed and every OpenAL call is
 * written down. From the repository root, in Git Bash (MSYS_NO_PATHCONV keeps Git Bash from rewriting the class
 * path):
 *
 *   JDK="C:/Program Files/Java/jdk-25/bin"; OUT=target/java-ref/sound; GAME=D:/Downoloads/MinecraftMod/minecraft/bin
 *   "$JDK/javac" -d $OUT -cp $GAME tools/java-ref/stubs/org/lwjgl/openal/AL10.java tools/java-ref/SoundRef.java
 *   MSYS_NO_PATHCONV=1 "$JDK/java" -cp "$OUT;$GAME" SoundRef > crates/audio/tests/data/sound_ref.txt.new
 *   mv crates/audio/tests/data/sound_ref.txt.new crates/audio/tests/data/sound_ref.txt
 *
 * Keep this file ASCII (other characters as backslash-u escapes). Text that may hold spaces or other characters is
 * printed as the hex of its UTF-8 bytes, "-" for an empty string. Floats and doubles are printed as raw bits in hex.
 * No sound files are read or written: the files named here are empty, invented or missing.
 */
public class SoundRef {
    static PrintStream out;
    static final ByteArrayOutputStream CAPTURED = new ByteArrayOutputStream();
    static Path tmp;

    public static void main(String[] args) throws Exception {
        out = new PrintStream(new FileOutputStream(FileDescriptor.out), false, "UTF-8");
        // The game's own messages ("Cannot read sound ...") are caught here: they show which file it tried to open.
        System.setOut(new PrintStream(CAPTURED, true, "UTF-8"));
        tmp = Files.createTempDirectory("soundref");
        digits();
        listOrder();
        uris();
        mus();
        names();
        picks();
        music();
        trace();
        out.flush();
    }

    // ---------------------------------------------------------------------------------------------------------------
    // Helpers

    static String hex(String s) {
        if (s.isEmpty()) {
            return "-";
        }
        StringBuilder b = new StringBuilder();
        for (byte x : s.getBytes(StandardCharsets.UTF_8)) {
            b.append(String.format("%02x", x & 0xFF));
        }
        return b.toString();
    }

    static String hex(byte[] bytes) {
        StringBuilder b = new StringBuilder();
        for (byte x : bytes) {
            b.append(String.format("%02x", x & 0xFF));
        }
        return b.length() == 0 ? "-" : b.toString();
    }

    static String fx(float v) {
        return Integer.toHexString(Float.floatToRawIntBits(v));
    }

    static String dx(double v) {
        return Long.toHexString(Double.doubleToRawLongBits(v));
    }

    static Field field(Class<?> c, String name) throws Exception {
        Field f = c.getDeclaredField(name);
        f.setAccessible(true);
        return f;
    }

    static Object get(Object o, String name) throws Exception {
        return field(o.getClass(), name).get(o);
    }

    static void set(Object o, String name, Object value) throws Exception {
        field(o.getClass(), name).set(o, value);
    }

    static String takeCaptured() {
        String s = new String(CAPTURED.toByteArray(), StandardCharsets.UTF_8);
        CAPTURED.reset();
        return s;
    }

    // ---------------------------------------------------------------------------------------------------------------
    // Character.isDigit over the BMP: SoundRepository trims trailing characters with it.

    static void digits() {
        int start = -1;
        for (int c = 0; c <= 0x10000; c++) {
            boolean d = c < 0x10000 && Character.isDigit((char)c);
            if (d && start < 0) {
                start = c;
            }
            if (!d && start >= 0) {
                out.println("digit " + Integer.toHexString(start) + " " + Integer.toHexString(c - 1));
                start = -1;
            }
        }
    }

    // ---------------------------------------------------------------------------------------------------------------
    // The order File.listFiles gives on this machine: the order the game adds sound files in.

    static void listOrder() throws Exception {
        String[] files = {
            "grass1.ogg", "grass10.ogg", "grass2.ogg", "Grass3.ogg", "a_b.ogg", "ab.ogg", "aB2.ogg", "B.ogg", "_x.ogg",
            "[y].ogg", "~z.ogg", "1.ogg", "10.ogg", "9.ogg", "a b.ogg", "a-b.ogg", "a.b.ogg", "\u00e4.ogg", "\u00c5.ogg",
            "\u0436.ogg", "Z.ogg", "{q}.ogg", "^.ogg", "`.ogg", "\u00df.ogg", "s.ogg", "\u00ff.ogg", "\u00e9t\u00e9.ogg",
            "e.ogg", "f.ogg", "#.ogg", "!.ogg", "+.ogg", "=.ogg", "@.ogg"
        };
        String[] dirs = {"newsound", "sound", "Music", "streaming", "newmusic", "zz"};
        File dir = Files.createDirectory(tmp.resolve("order")).toFile();
        for (String f : files) {
            new File(dir, f).createNewFile();
        }
        for (String d : dirs) {
            new File(dir, d).mkdir();
        }
        StringBuilder b = new StringBuilder("listorder");
        for (File f : dir.listFiles()) {
            b.append(' ').append(hex(f.getName()));
        }
        out.println(b);
    }

    // ---------------------------------------------------------------------------------------------------------------
    // A file's name as the last segment of its URL path (File.toURI), and that segment's hash: the .mus key.

    static final String[] URI_NAMES = {
        "calm1.mus", "where are we now.mus", "a#b.mus", "100%.mus", "\u00e4\u00f6.mus", "a[b]c.mus", "x y+z.mus",
        "semi;colon,=&$@!~'()-_.mus", "{curly}^`.mus", "\u3000ideographic.mus", "\u00a0nbsp.mus", "13.mus", "X.MUS",
        "\u0436\u0443\u043a.mus", "\u20ac.mus"
    };

    static void uris() throws Exception {
        for (String name : URI_NAMES) {
            String path = new File(tmp.toFile(), name).toURI().toURL().getPath();
            String segment = path.substring(path.lastIndexOf('/') + 1);
            out.println("uri " + hex(name) + " " + hex(segment) + " " + segment.hashCode());
        }
    }

    // ---------------------------------------------------------------------------------------------------------------
    // AudioFiles.read: the bytes of a file, unscrambled if it is a .mus file.

    static void mus() throws Exception {
        Method read = Class.forName("net.minecraft.client.sound.AudioFiles").getDeclaredMethod("read", URL.class);
        read.setAccessible(true);
        String[] names = {"calm1.mus", "where are we now.mus", "X.MUS", "plain.ogg", "hal2.mus", "a#b.mus", "\u00e4\u00f6.mus"};
        File dir = Files.createDirectory(tmp.resolve("mus")).toFile();
        for (int i = 0; i < names.length; i++) {
            byte[] bytes = new byte[96 + 32 * i];
            new Random(17 + i).nextBytes(bytes);
            File file = new File(dir, names[i]);
            Files.write(file.toPath(), bytes);
            byte[] result = (byte[])read.invoke(null, file.toURI().toURL());
            out.println("mus " + hex(names[i]) + " " + hex(bytes) + " " + hex(result));
        }
    }

    // ---------------------------------------------------------------------------------------------------------------
    // SoundRepository.add: a file's path to its sound name.

    static final String[] NAME_CASES = {
        "step/grass1.ogg", "step/grass10.ogg", "random/bow.ogg", "random/door_open.ogg", "mob/zombiepig/zpig1.ogg",
        "liquid/water.ogg", "13.ogg", "noext", ".ogg", "a.b/c1.ogg", "dir/x2.y3.ogg", "step/stone1.OGG", "mob/cat/hiss1.ogg",
        "step/wood\u0663.ogg", "step/wood\u00b2.ogg", "a1/b.ogg", "ab12cd34.ogg", "x/1.ogg", "1/2.ogg", "where are we now.ogg",
        "cat.ogg", "11.ogg", "dir/.ogg", "dir/9.mus", "x\uff19.ogg", "x\ud835\udfce.ogg", "a/b/c/d4.wav", "random/old_explode.ogg",
        "dog1..ogg", "\u0436\u0443\u043a2.ogg"
    };

    static void names() throws Exception {
        Class<?> repoClass = Class.forName("net.minecraft.client.sound.SoundRepository");
        for (int trim = 1; trim >= 0; trim--) {
            for (String name : NAME_CASES) {
                Object repo = repoClass.getConstructor().newInstance();
                set(repo, "trimDigits", trim == 1);
                String key;
                try {
                    repoClass.getMethod("add", String.class, File.class).invoke(repo, name, new File(tmp.toFile(), "x.ogg"));
                    @SuppressWarnings("unchecked")
                    Map<String, ?> urls = (Map<String, ?>)get(repo, "urls");
                    key = hex(urls.keySet().iterator().next());
                } catch (java.lang.reflect.InvocationTargetException e) {
                    key = "!" + e.getCause().getClass().getSimpleName();
                }
                out.println("name " + trim + " " + hex(name) + " " + key);
            }
        }
    }

    // ---------------------------------------------------------------------------------------------------------------
    // SoundRepository.get and .any with a fixed random: which file each call picks.

    static final String[] SOUND_FILES = {
        "newsound/damage/hurtflesh1.ogg", "newsound/damage/hurtflesh2.ogg", "newsound/damage/hurtflesh3.ogg",
        "newsound/mob/zombie1.ogg", "newsound/mob/zombie2.ogg", "newsound/mob/zombie3.ogg",
        "newsound/random/bow.ogg", "newsound/random/broken.ogg", "newsound/random/click.ogg",
        "newsound/random/door_close.ogg", "newsound/random/door_open.ogg",
        "newsound/step/grass1.ogg", "newsound/step/grass2.ogg", "newsound/step/grass3.ogg", "newsound/step/grass4.ogg",
        "newsound/step/stone1.ogg", "newsound/step/stone2.ogg", "newsound/step/stone3.ogg", "newsound/step/stone4.ogg",
        "sound/random/click.ogg", "sound/step/grass1.ogg", "sound/step/grass2.ogg", "sound/step/grass3.ogg",
        "sound/step/grass4.ogg", "sound/random/explode.ogg"
    };
    static final String[] QUERY_NAMES = {
        "damage.hurtflesh", "mob.zombie", "random.bow", "random.broken", "random.click", "random.door_close",
        "random.door_open", "step.grass", "step.stone", "random.explode", "missing.sound", "step", "step.grass1"
    };

    /** The name the game gives a file: its path without the category folder. */
    static String nameOf(String relpath) {
        return relpath.substring(relpath.indexOf('/') + 1);
    }

    static void picks() throws Exception {
        Class<?> repoClass = Class.forName("net.minecraft.client.sound.SoundRepository");
        Method add = repoClass.getMethod("add", String.class, File.class);
        Method getM = repoClass.getMethod("get", String.class);
        Method any = repoClass.getMethod("any");
        for (String f : SOUND_FILES) {
            out.println("add " + f);
        }
        long[] seeds = {0L, 1L, 42L, -1L, 8675309L, Long.MIN_VALUE};
        for (long seed : seeds) {
            Object repo = repoClass.getConstructor().newInstance();
            set(repo, "random", new Random(seed));
            Map<URL, String> back = new LinkedHashMap<>();
            for (String f : SOUND_FILES) {
                File file = new File(tmp.toFile(), "picks/" + f);
                add.invoke(repo, nameOf(f), file);
                back.put(file.toURI().toURL(), f);
            }
            out.println("seed " + seed);
            Random queries = new Random(99 + seed);
            for (int i = 0; i < 240; i++) {
                if (i % 12 == 11) {
                    Object s = any.invoke(repo);
                    out.println("any " + (s == null ? "null" : back.get((URL)field(s.getClass(), "url").get(s))));
                } else {
                    String q = QUERY_NAMES[queries.nextInt(QUERY_NAMES.length)];
                    Object s = getM.invoke(repo, q);
                    out.println("get " + q + " " + (s == null ? "null" : back.get((URL)field(s.getClass(), "url").get(s))));
                }
            }
        }
    }

    // ---------------------------------------------------------------------------------------------------------------
    // The engine, set up as init() leaves it but without opening OpenAL. Its randoms are seeded: the game seeds them
    // from the clock (new Random()), and noMusicDelay is the engine random's first int, as its field initialiser has it.

    static Object engine(long seed, float sound, float music) throws Exception {
        Class<?> engineClass = Class.forName("net.minecraft.client.sound.SoundEngine");
        Object engine = engineClass.getConstructor().newInstance();
        Random random = new Random(seed);
        set(engine, "random", random);
        set(engine, "noMusicDelay", random.nextInt(12000));
        set(get(engine, "songs"), "random", new Random(seed + 1));
        set(get(engine, "sounds"), "random", new Random(seed + 2));
        set(get(engine, "streamingSounds"), "random", new Random(seed + 3));
        set(get(engine, "streamingSounds"), "trimDigits", false);
        Object options = Class.forName("net.minecraft.client.Options").getConstructor().newInstance();
        options.getClass().getField("sound").setFloat(options, sound);
        options.getClass().getField("music").setFloat(options, music);
        set(engine, "options", options);
        set(engine, "loaded", true);
        set(engine, "context", 1L);
        return engine;
    }

    static void setOptions(Object engine, float sound, float music) throws Exception {
        Object options = get(engine, "options");
        options.getClass().getField("sound").setFloat(options, sound);
        options.getClass().getField("music").setFloat(options, music);
        engine.getClass().getMethod("updateOptions").invoke(engine);
    }

    /** Which of the files the game's message names, by its URL. */
    static String named(String message, Map<URL, String> files) {
        String found = null;
        for (Map.Entry<URL, String> e : files.entrySet()) {
            if (message.contains(e.getKey().toString() + ":")) {
                found = e.getValue();
            }
        }
        return found;
    }

    // ---------------------------------------------------------------------------------------------------------------
    // playMusicTick: when songs start and which. The songs are missing files, so each fails to open at once, as a
    // song does that ends at once; the delay before the next is what this checks.

    static final String[] SONG_FILES = {
        "music/calm1.ogg", "music/calm2.ogg", "music/calm3.ogg", "newmusic/hal1.ogg", "newmusic/hal2.ogg",
        "newmusic/piano1.wav", "newmusic/nuance1.ogg"
    };

    static void music() throws Exception {
        long[] seeds = {0L, 1L, 42L, -7L};
        for (String f : SONG_FILES) {
            out.println("song " + f);
        }
        for (long seed : seeds) {
            Object engine = engine(seed, 1.0F, 1.0F);
            Method tick = engine.getClass().getMethod("playMusicTick");
            Method addMusic = engine.getClass().getMethod("addMusic", String.class, File.class);
            Map<URL, String> files = new LinkedHashMap<>();
            out.println("music " + seed + " " + get(engine, "noMusicDelay"));
            takeCaptured();
            int ticks = 120000;
            for (int t = 0; t < ticks; t++) {
                if (t == 3000) {
                    // The songs arrive late, as the game's background loader adds them while it runs.
                    for (String f : SONG_FILES) {
                        File file = new File(tmp.toFile(), "songs/" + f);
                        addMusic.invoke(engine, nameOf(f), file);
                        files.put(file.toURI().toURL(), f);
                    }
                    out.println("addsongs " + t);
                }
                if (t == 40000) {
                    setOptions(engine, 1.0F, 0.0F);
                    out.println("options " + t + " " + fx(1.0F) + " " + fx(0.0F));
                }
                if (t == 52000) {
                    setOptions(engine, 0.5F, 0.25F);
                    out.println("options " + t + " " + fx(0.5F) + " " + fx(0.25F));
                }
                int before = (Integer)get(engine, "noMusicDelay");
                tick.invoke(engine);
                int after = (Integer)get(engine, "noMusicDelay");
                String said = takeCaptured();
                if (!said.isEmpty() || after > before) {
                    String f = named(said, files);
                    out.println("pick " + t + " " + (f == null ? "?" : f) + " " + after);
                }
                if (t % 5000 == 0) {
                    out.println("delay " + t + " " + after);
                }
            }
            out.println("musicend " + ticks + " " + get(engine, "noMusicDelay"));
        }
    }

    // ---------------------------------------------------------------------------------------------------------------
    // play, playUI, playStreaming and update: every OpenAL call, for a long scripted run.

    static final int FIRST_SOURCE = 101;

    static void trace() throws Exception {
        long seed = 31337L;
        Object engine = engine(seed, 1.0F, 1.0F);
        Class<?> ec = engine.getClass();
        int[] sources = (int[])get(engine, "sources");
        for (int i = 0; i < sources.length; i++) {
            sources[i] = FIRST_SOURCE + i;
        }
        @SuppressWarnings("unchecked")
        Map<URL, Integer> buffers = (Map<URL, Integer>)get(engine, "buffers");
        Map<URL, String> files = new LinkedHashMap<>();
        Method add = ec.getMethod("add", String.class, File.class);
        Method addStreaming = ec.getMethod("addStreaming", String.class, File.class);
        out.println("trace " + seed + " " + FIRST_SOURCE);
        for (int i = 0; i < SOUND_FILES.length; i++) {
            String f = SOUND_FILES[i];
            File file = new File(tmp.toFile(), "trace/" + f);
            add.invoke(engine, nameOf(f), file);
            files.put(file.toURI().toURL(), f);
            // Every sound has a buffer as if decoded already, except "broken", which cannot be read.
            if (!f.endsWith("broken.ogg")) {
                buffers.put(file.toURI().toURL(), 1000 + i);
            }
        }
        String[] records = {"streaming/13.ogg", "streaming/cat.ogg", "streaming/11.ogg", "streaming/where are we now.ogg"};
        for (String f : records) {
            File file = new File(tmp.toFile(), "trace/" + f);
            addStreaming.invoke(engine, nameOf(f), file);
            files.put(file.toURI().toURL(), f);
            out.println("record " + hex(f));
        }

        Class<?> mobClass = Class.forName("net.minecraft.world.entity.animal.Pig");
        Field unsafeField = Class.forName("sun.misc.Unsafe").getDeclaredField("theUnsafe");
        unsafeField.setAccessible(true);
        Object unsafe = unsafeField.get(null);
        Object mob = unsafe.getClass().getMethod("allocateInstance", Class.class).invoke(unsafe, mobClass);
        Class<?> entity = Class.forName("net.minecraft.world.entity.Entity");
        Class<?> mobBase = Class.forName("net.minecraft.world.entity.Mob");
        Method update = ec.getMethod("update", mobBase, float.class);
        Method play = ec.getMethod("play", String.class, float.class, float.class, float.class, float.class, float.class);
        Method playUI = ec.getMethod("playUI", String.class, float.class, float.class);
        Method playStreaming = ec.getMethod("playStreaming", String.class, float.class, float.class, float.class, float.class, float.class);

        String[] names = QUERY_NAMES;
        String[] recordNames = {"13", "cat", "11", "where are we now", "missing", null};
        Random g = new Random(12345L);
        List<String> ops = new ArrayList<>();
        // First fill every source with loud sounds, which nothing may cut off; then a quiet one and a UI sound find no
        // source. Then a long random run.
        for (int i = 0; i < 30; i++) {
            ops.add("play step.grass " + fx(i) + " " + fx(64.0F) + " " + fx(-i) + " " + fx(2.0F) + " " + fx(1.0F));
        }
        ops.add("play random.click " + fx(0.0F) + " " + fx(64.0F) + " " + fx(0.0F) + " " + fx(1.0F) + " " + fx(1.0F));
        ops.add("ui random.click " + fx(1.0F) + " " + fx(1.0F));
        for (int i = 0; i < 28; i++) {
            ops.add("stop " + i);
        }
        for (int i = 0; i < 900; i++) {
            int r = g.nextInt(100);
            if (r < 45) {
                String name = names[g.nextInt(names.length)];
                float x = (g.nextFloat() - 0.5F) * 80.0F;
                float y = g.nextFloat() * 128.0F;
                float z = (g.nextFloat() - 0.5F) * 80.0F;
                int kind = g.nextInt(10);
                float volume = kind == 0 ? 0.0F : kind == 1 ? -0.25F : kind <= 3 ? 1.0F + g.nextFloat() * 2.0F : g.nextFloat();
                float pitch = 0.5F + g.nextFloat() * 1.5F;
                ops.add("play " + name + " " + fx(x) + " " + fx(y) + " " + fx(z) + " " + fx(volume) + " " + fx(pitch));
            } else if (r < 60) {
                String name = names[g.nextInt(names.length)];
                float volume = g.nextInt(8) == 0 ? -0.5F : g.nextFloat() * 1.5F;
                float pitch = g.nextFloat() * 0.4F + 0.8F;
                ops.add("ui " + name + " " + fx(volume) + " " + fx(pitch));
            } else if (r < 78) {
                ops.add("stop " + g.nextInt(28));
            } else if (r < 88) {
                double xo = (g.nextDouble() - 0.5) * 1000.0;
                double yo = g.nextDouble() * 128.0;
                double zo = (g.nextDouble() - 0.5) * 1000.0;
                float yRotO = (g.nextFloat() - 0.5F) * 720.0F;
                ops.add("listener " + dx(xo) + " " + dx(yo) + " " + dx(zo) + " " + dx(xo + (g.nextDouble() - 0.5) * 2.0) + " "
                    + dx(yo + (g.nextDouble() - 0.5)) + " " + dx(zo + (g.nextDouble() - 0.5) * 2.0) + " " + fx(yRotO) + " "
                    + fx(yRotO + (g.nextFloat() - 0.5F) * 40.0F) + " " + fx(g.nextFloat()));
            } else if (r < 93) {
                float[] choices = {0.0F, 0.5F, 1.0F, g.nextFloat()};
                ops.add("options " + fx(choices[g.nextInt(4)]) + " " + fx(choices[g.nextInt(4)]));
            } else {
                String name = recordNames[g.nextInt(recordNames.length)];
                float volume = g.nextInt(5) == 0 ? 0.0F : 1.0F;
                ops.add("stream " + (name == null ? "null" : hex(name)) + " " + fx(g.nextInt(200) - 100) + " " + fx(g.nextInt(128))
                    + " " + fx(g.nextInt(200) - 100) + " " + fx(volume));
            }
        }
        // End with sound on, so the last listener and plays are traced.
        ops.add("options " + fx(1.0F) + " " + fx(1.0F));

        takeCaptured();
        for (String op : ops) {
            String[] w = op.split(" ");
            out.println("op " + op);
            AL10.CALLS.clear();
            switch (w[0]) {
                case "play":
                    play.invoke(engine, w[1], f(w[2]), f(w[3]), f(w[4]), f(w[5]), f(w[6]));
                    break;
                case "ui":
                    playUI.invoke(engine, w[1], f(w[2]), f(w[3]));
                    break;
                case "stop":
                    AL10.STATE.put(FIRST_SOURCE + Integer.parseInt(w[1]), AL10.AL_STOPPED);
                    break;
                case "listener":
                    field(entity, "xo").setDouble(mob, d(w[1]));
                    field(entity, "yo").setDouble(mob, d(w[2]));
                    field(entity, "zo").setDouble(mob, d(w[3]));
                    field(entity, "x").setDouble(mob, d(w[4]));
                    field(entity, "y").setDouble(mob, d(w[5]));
                    field(entity, "z").setDouble(mob, d(w[6]));
                    field(entity, "yRotO").setFloat(mob, f(w[7]));
                    field(entity, "yRot").setFloat(mob, f(w[8]));
                    update.invoke(engine, mob, f(w[9]));
                    break;
                case "options":
                    setOptions(engine, f(w[1]), f(w[2]));
                    break;
                case "stream":
                    String name = w[1].equals("null") ? null : new String(unhex(w[1]), StandardCharsets.UTF_8);
                    playStreaming.invoke(engine, name, f(w[2]), f(w[3]), f(w[4]), f(w[5]), 1.0F);
                    break;
                default:
                    throw new IllegalStateException(op);
            }
            for (String call : AL10.CALLS) {
                out.println("al " + call);
            }
            String said = takeCaptured();
            if (!said.isEmpty()) {
                String f = named(said, files);
                out.println("opened " + (f == null ? "?" : hex(f)));
            }
        }
        out.println("traceend");
    }

    static float f(String hexBits) {
        return Float.intBitsToFloat((int)Long.parseLong(hexBits, 16));
    }

    static double d(String hexBits) {
        return Double.longBitsToDouble(Long.parseUnsignedLong(hexBits, 16));
    }

    static byte[] unhex(String s) {
        if (s.equals("-")) {
            return new byte[0];
        }
        byte[] b = new byte[s.length() / 2];
        for (int i = 0; i < b.length; i++) {
            b[i] = (byte)Integer.parseInt(s.substring(2 * i, 2 * i + 2), 16);
        }
        return b;
    }
}
