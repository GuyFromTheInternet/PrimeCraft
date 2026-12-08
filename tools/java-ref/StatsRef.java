import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.PrintStream;
import java.lang.reflect.Field;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Properties;
import java.util.Random;
import java.util.TreeMap;
import net.minecraft.client.User;
import net.minecraft.client.locale.Language;
import net.minecraft.stats.Achievement;
import net.minecraft.stats.Achievements;
import net.minecraft.stats.ItemStat;
import net.minecraft.stats.PlayerStats;
import net.minecraft.stats.SaltedMD5;
import net.minecraft.stats.Stat;
import net.minecraft.stats.Stats;

/**
 * Prints reference data for the stats parity tests (crates/world/tests/stats_parity.rs and
 * crates/client/tests/stats_files.rs), from the Java game's classes.
 *
 *   JAVA="C:/Program Files/Java/jdk-25/bin/java.exe"
 *   CP="D:/Downoloads/MinecraftMod/minecraft/bin;D:/Downoloads/MinecraftMod/jars/minecraft.jar"
 *   US=(-Duser.language=en -Duser.country=US)
 *   RU=(-Duser.language=ru -Duser.country=RU)
 *   "$JAVA" "${US[@]}" -cp "$CP" tools/java-ref/StatsRef.java registry | gzip -9n > crates/world/tests/data/stats_registry.txt.gz.new
 *   "$JAVA" "${US[@]}" -cp "$CP" tools/java-ref/StatsRef.java formats | gzip -9n > crates/world/tests/data/stats_formats_en.txt.gz.new
 *   "$JAVA" "${RU[@]}" -cp "$CP" tools/java-ref/StatsRef.java formats | gzip -9n > crates/world/tests/data/stats_formats_ru.txt.gz.new
 *   "$JAVA" "${US[@]}" -cp "$CP" tools/java-ref/StatsRef.java files target/statsref | gzip -9n > crates/client/tests/data/stats_files.txt.gz.new
 *
 * (then rename each .new file over the old one). The original b1.7.3 jar comes after the compiled game only for its
 * achievement/map.txt, which gives every stat the map id its checksum is made of: the game ran with it, and without
 * it every map id is null (AchievementIds prints a NullPointerException and carries on). No class is taken from it:
 * its classes have other names.
 *
 * Stats are made the way the game makes them: Stats.init() first, before anything touches Tile or Item, as
 * Minecraft's constructor does. The order of Stats.allStats depends on that.
 *
 * Text goes through the game's own I18n, with the language swapped for one in which every key reads
 * "{key:%s}". So a name made from a key and a block's name shows both keys: "{stat.mineBlock:{tile.stone.name:%s}}".
 *
 * Keep this file ASCII. Each line is "<key> <values...>", tab separated where a value may hold a space.
 *
 * registry: every stat in idToStatMap (by id) with its class, local-only flag, map id, value format, item id, name,
 * and whether it is still in allStats; allStats in order; the general, item and block lists; the four arrays; each
 * achievement with its place, parent, icon, frame and description; the map's bounds.
 *
 * formats: each value format on chosen and random values. Stat's DecimalFormat takes its decimal separator from the
 * machine's locale, so this runs under en_US and under ru_RU ("1.50 km" and "1,50 km").
 *
 * files: SaltedMD5 on strings ("md5 salt text hash", in hex); PlayerStats.toJson on maps in a chosen order ("json
 * name sessionid id:count,... file"); PlayerStats.parse on good and bad files ("parse file result", the result being
 * "null", "throws <exception>" or "map id=count ..." by id); and the real PlayerStats and StatsSyncher on a folder
 * under the given one: a player awards stats and saves, and a second start finds the saved file and a stats file in
 * the working folder under its old, capitalised names, loads them, awards more and saves again.
 */
public class StatsRef {
    static final StringBuilder out = new StringBuilder();

    /** A language in which every key reads "{key:%s}". */
    static class Keys extends Properties {
        @Override
        public String getProperty(String key, String def) {
            return "{" + key + ":%s}";
        }

        @Override
        public String getProperty(String key) {
            return this.getProperty(key, null);
        }
    }

    static void useKeys() throws Exception {
        Field repository = Language.class.getDeclaredField("languageRepository");
        repository.setAccessible(true);
        repository.set(Language.getInstance(), new Keys());
    }

    static Object get(Object o, Class<?> c, String name) throws Exception {
        Field f = c.getDeclaredField(name);
        f.setAccessible(true);
        return f.get(o);
    }

    static String hex(byte[] bytes) {
        StringBuilder sb = new StringBuilder();
        for (byte b : bytes) {
            sb.append(String.format("%02x", b & 0xFF));
        }
        return sb.toString();
    }

    static String hex(String s) {
        return hex(s.getBytes(StandardCharsets.UTF_8));
    }

    // ---- registry -------------------------------------------------------------------------------------------------

    static String format(Stat s) throws Exception {
        Object f = get(s, Stat.class, "valueFormat");
        if (f == Stat.plainFormat) {
            return "plain";
        } else if (f == Stat.timeFormat) {
            return "time";
        } else if (f == Stat.distanceFormat) {
            return "distance";
        }
        return "?";
    }

    static String kind(Stat s) {
        if (s instanceof Achievement) {
            return "achievement";
        } else if (s instanceof ItemStat) {
            return "item";
        }
        return "general";
    }

    static String describe(Stat s) throws Exception {
        String item = s instanceof ItemStat ? "" + ((ItemStat)s).getItemId() : "-";
        return s.id + "\t" + kind(s) + "\t" + (s.localOnly ? 1 : 0) + "\t" + s.mapId + "\t" + format(s) + "\t" + item
            + "\t" + s.getName() + "\t" + (s.isAchievement() ? 1 : 0);
    }

    static String ids(List<? extends Stat> list) {
        StringBuilder sb = new StringBuilder();
        for (Stat s : list) {
            sb.append(' ').append(s.id);
        }
        return sb.toString();
    }

    static void array(String name, Stat[] stats) {
        for (int i = 0; i < stats.length; i++) {
            if (stats[i] != null) {
                out.append(name).append(' ').append(i).append(' ').append(stats[i].id).append('\n');
            }
        }
    }

    @SuppressWarnings("unchecked")
    static void registry() throws Exception {
        Achievements.openInventory.setDescriptionFormatter(description -> String.format(description, "E"));
        Map<Integer, Stat> byId = new TreeMap<>((Map<Integer, Stat>)get(null, Stats.class, "idToStatMap"));
        for (Stat s : byId.values()) {
            out.append("stat\t").append(describe(s)).append('\t').append(Stats.allStats.contains(s) ? 1 : 0).append('\n');
        }
        out.append("all").append(ids(Stats.allStats)).append('\n');
        out.append("general").append(ids(Stats.general)).append('\n');
        out.append("items").append(ids(Stats.itemStats)).append('\n');
        out.append("blocks").append(ids(Stats.blockStats)).append('\n');
        array("blockMined", Stats.blockMined);
        array("itemCrafted", Stats.itemCrafted);
        array("itemUsed", Stats.itemUsed);
        array("itemBroken", Stats.itemBroken);
        for (int i = 0; i < Achievements.achievements.size(); i++) {
            Achievement a = Achievements.achievements.get(i);
            out.append("achievement\t").append(i).append('\t').append(a.id).append('\t').append(a.x).append('\t')
                .append(a.y).append('\t').append(a.parent == null ? "-" : "" + a.parent.id).append('\t')
                .append(a.hasOtherFrame() ? 1 : 0).append('\t').append(a.icon.id).append(':').append(a.icon.count)
                .append(':').append(a.icon.getAuxValue()).append('\t').append(a.getName()).append('\t')
                .append(a.getDescription()).append('\n');
        }
        out.append("bounds ").append(Achievements.minX).append(' ').append(Achievements.minY).append(' ')
            .append(Achievements.maxX).append(' ').append(Achievements.maxY).append('\n');
    }

    // ---- formats --------------------------------------------------------------------------------------------------

    static void formats() {
        List<Integer> values = new ArrayList<>();
        for (int v = -200; v <= 1300; v++) {
            values.add(v);
        }
        int[] edges = {20, 50, 600, 1200, 36000, 50000, 72000, 864000, 1728000, 315360000, 630720000};
        for (int e : edges) {
            for (int d = -3; d <= 3; d++) {
                values.add(e + d);
                values.add(-(e + d));
            }
        }
        Random random = new Random(22L);
        for (int i = 0; i < 3000; i++) {
            int bits = random.nextInt(32);
            values.add(random.nextInt() >> bits);
        }
        values.add(Integer.MAX_VALUE);
        values.add(Integer.MIN_VALUE);
        values.add(Integer.MAX_VALUE - 1);
        values.add(Integer.MIN_VALUE + 1);
        for (int v : values) {
            out.append("fmt\t").append(v).append('\t').append(Stats.jump.formatValue(v)).append('\t')
                .append(Stats.playOneMinute.formatValue(v)).append('\t').append(Stats.walkOneCm.formatValue(v))
                .append('\n');
        }
    }

    // ---- files ----------------------------------------------------------------------------------------------------

    static String parsed(String json) {
        PrintStream stderr = System.err;
        System.setErr(new PrintStream(java.io.OutputStream.nullOutputStream()));
        try {
            Map<Stat, Integer> map = PlayerStats.parse(json);
            if (map == null) {
                return "null";
            }
            TreeMap<Integer, Integer> sorted = new TreeMap<>();
            for (Map.Entry<Stat, Integer> e : map.entrySet()) {
                sorted.put(e.getKey().id, e.getValue());
            }
            StringBuilder sb = new StringBuilder("map");
            for (Map.Entry<Integer, Integer> e : sorted.entrySet()) {
                sb.append(' ').append(e.getKey()).append('=').append(e.getValue());
            }
            return sb.toString();
        } catch (Throwable t) {
            return "throws " + t.getClass().getSimpleName();
        } finally {
            System.setErr(stderr);
        }
    }

    static void parse(String json) {
        out.append("parse ").append(hex(json)).append(' ').append(parsed(json)).append('\n');
    }

    /** A map of stats by id, in the order given. */
    static LinkedHashMap<Stat, Integer> stats(int... idValue) {
        LinkedHashMap<Stat, Integer> map = new LinkedHashMap<>();
        for (int i = 0; i < idValue.length; i += 2) {
            map.put(Stats.getStat(idValue[i]), idValue[i + 1]);
        }
        return map;
    }

    static void json(String name, String sid, LinkedHashMap<Stat, Integer> map) {
        String json = PlayerStats.toJson(name, sid, map);
        StringBuilder entries = new StringBuilder();
        for (Map.Entry<Stat, Integer> e : map.entrySet()) {
            entries.append(entries.length() == 0 ? "" : ",").append(e.getKey().id).append(':').append(e.getValue());
        }
        out.append("json ").append(name == null ? "-" : hex(name)).append(' ').append(sid == null ? "-" : hex(sid))
            .append(' ').append(entries.length() == 0 ? "-" : entries).append(' ').append(hex(json)).append('\n');
    }

    static byte[] read(File f) throws Exception {
        return Files.readAllBytes(f.toPath());
    }

    static void listing(String what, File dir) {
        String[] names = dir.list();
        Arrays.sort(names);
        out.append(what);
        for (String n : names) {
            out.append(' ').append(n);
        }
        out.append('\n');
    }

    static void waitIdle(PlayerStats ps) throws Exception {
        Object syncher = get(ps, PlayerStats.class, "syncher");
        Field busy = syncher.getClass().getDeclaredField("busy");
        busy.setAccessible(true);
        for (int i = 0; i < 200 && busy.getBoolean(syncher); i++) {
            Thread.sleep(10L);
        }
    }

    static void totals(String what, PlayerStats ps) throws Exception {
        @SuppressWarnings("unchecked")
        Map<Integer, Stat> byId = new TreeMap<>((Map<Integer, Stat>)get(null, Stats.class, "idToStatMap"));
        out.append(what);
        for (Stat s : byId.values()) {
            @SuppressWarnings("unchecked")
            Map<Stat, Integer> totals = (Map<Stat, Integer>)get(ps, PlayerStats.class, "totals");
            if (totals.containsKey(s)) {
                out.append(' ').append(s.id).append('=').append(ps.getValue(s));
            }
        }
        out.append('\n');
        out.append(what).append("-achievements");
        for (Achievement a : Achievements.achievements) {
            out.append(' ').append(ps.hasAchievement(a) ? 1 : 0).append(ps.hasParent(a) ? 1 : 0);
        }
        out.append('\n');
    }

    static void deleteTree(File f) {
        File[] children = f.listFiles();
        if (children != null) {
            for (File c : children) {
                deleteTree(c);
            }
        }
        f.delete();
    }

    static void files(File base) throws Exception {
        // SaltedMD5: the salts the game uses and others, and strings whose hash has leading zeros.
        String[][] md5 = {
            {"local", ""}, {"local", "abc"}, {"", ""}, {"local", "43ddd8b48469d9a8c011718aa846facb,5,"},
            {"s\u00e9ssion", "x"}, {"local", "\u00e9\u00e9\u00e9"}, {"local", "\ud83d\ude00"}, {"local", "null,1,"},
        };
        for (String[] m : md5) {
            out.append("md5 ").append(hex(m[0])).append(' ').append(hex(m[1])).append(' ')
                .append(new SaltedMD5(m[0]).hash(m[1])).append('\n');
        }
        for (int i = 0; i < 400; i++) {
            out.append("md5 ").append(hex("local")).append(' ').append(hex("" + i)).append(' ')
                .append(new SaltedMD5("local").hash("" + i)).append('\n');
        }

        // toJson, on maps in a chosen order.
        json("Steve", "local", stats());
        json("Steve", "local", stats(1000, 1));
        json("Steve", "local", stats(2022, 3, 1000, 7, 5242880, 1, 5242881, 2, 16777217, 12, 16842752 + 58, 1,
            16908288 + 270, 40, 16973824 + 270, 1, 2000, 123456, 2021, -5, 1100, 0));
        json(null, "local", stats(2020, 9));
        json("x", null, stats(2020, 9));
        json("Name\"With\\Odd\u00e9", "local", stats(5242883, 1, 2011, 2147483647, 2010, -2147483648));
        json("Steve", "other", stats(2023, 4, 2024, 1));
        // Every stat, in id order.
        @SuppressWarnings("unchecked")
        Map<Integer, Stat> byId = new TreeMap<>((Map<Integer, Stat>)get(null, Stats.class, "idToStatMap"));
        LinkedHashMap<Stat, Integer> all = new LinkedHashMap<>();
        int n = 1;
        for (Stat s : byId.values()) {
            all.put(s, n++);
        }
        json("Everyone", "local", all);

        // parse, on files that pass, fail their checksum, and break in each way the parser can.
        String good = PlayerStats.toJson("Steve", "local", stats(1000, 7, 2021, 30, 5242881, 1));
        parse(good);
        parse(good.replace("\r\n", ""));
        parse(good.replace("\r\n", "\n"));
        parse(good.replace("\"1000\":7", "\"1000\":8"));
        parse(good.replace("\"checksum\":\"", "\"checksum\":\"0"));
        parse(PlayerStats.toJson("Steve", "local", stats()));
        parse(PlayerStats.toJson(null, "local", stats(2020, 5)));
        parse(PlayerStats.toJson("Steve", "other", stats(2020, 5)));
        String sum = new SaltedMD5("local").hash(Stats.getStat(2020).mapId + ",5,");
        parse("{\"stats-change\":[{\"2020\":5},{\"99\":3}],\"checksum\":\"" + sum + "\"}");
        parse("{\"stats-change\":[{\"2020\":\"5\"}],\"checksum\":\"" + sum + "\"}");
        parse("{\"stats-change\":[{\"+2020\":5}],\"checksum\":\"" + sum + "\"}");
        parse("{\"stats-change\":[{\"2020\":5,\"2021\":6}],\"checksum\":\"" + sum + "\"}");
        parse("{\"stats-change\":[{\"2021\":6,\"2020\":5}],\"checksum\":\"" + sum + "\"}");
        parse("{\"stats-change\":[{\"2020\":4,\"2020\":5}],\"checksum\":\"" + sum + "\"}");
        String twice = new SaltedMD5("local").hash(Stats.getStat(2020).mapId + ",4," + Stats.getStat(2020).mapId + ",5,");
        parse("{\"stats-change\":[{\"2020\":4},{\"2020\":5}],\"checksum\":\"" + twice + "\"}");
        String[] bad = {
            "", " ", "[]", "{}", "{\"stats-change\":[]}", "{\"checksum\":\"x\"}", "{\"stats-change\":{},\"checksum\":\"x\"}",
            "{\"stats-change\":[1],\"checksum\":\"x\"}", "{\"stats-change\":[{}],\"checksum\":\"x\"}",
            "{\"stats-change\":[{\"2020\":5.5}],\"checksum\":\"x\"}", "{\"stats-change\":[{\"2020\":5E1}],\"checksum\":\"x\"}",
            "{\"stats-change\":[{\"2020\":5e1}],\"checksum\":\"x\"}", "{\"stats-change\":[{\"2020\":5.1.2}],\"checksum\":\"x\"}",
            "{\"stats-change\":[{\"2020\":05}],\"checksum\":\"x\"}", "{\"stats-change\":[{\"2020\":-}],\"checksum\":\"x\"}",
            "{\"stats-change\":[{\"2020\":true}],\"checksum\":\"x\"}", "{\"stats-change\":[{\"2020\":null}],\"checksum\":\"x\"}",
            "{\"stats-change\":[{\"2020\":[1]}],\"checksum\":\"x\"}", "{\"stats-change\":[{\"x\":5}],\"checksum\":\"x\"}",
            "{\"stats-change\":[{\"2020\":99999999999}],\"checksum\":\"x\"}", "{\"stats-change\":[],\"checksum\":5}",
            "{\"stats-change\":[]  ,  \"checksum\"  :  \"d6e8c6e1a0e3a0e1\"  }", "{\"stats-change\":[],\"checksum\":\"x\"} x",
            "{\"stats-change\":[],\"checksum\":\"x\"}}", "{\"stats-change\":[,],\"checksum\":\"x\"}",
            "{\"stats-change\":[],\"checksum\":\"x\",}", "{\"stats-change\":[],\"check\\u0073um\":\"x\"}",
            "{\"stats-change\":[],\"checksum\":\"\\q\"}", "{\"stats-change\":[],\"checksum\":\"\\u12g4\"}",
            "{\"stats-change\":[],\"checksum\":\"\\u12", "{\"stats-change\":[],\"checksum\":\"\\u",
            "{\"stats-change\":[],\"checksum\":\"x\"", "{\"stats-change\":[],\"checksum\":tru}", "{\"stats-change\":[],\"checksum\":fals}",
            "{\"stats-change\":[],\"checksum\":nul}", "{\"stats-change\":[{\"2020\":5}]", "{\"stats-change\":[{\"2020\":5",
            "{\"stats-change\":[{\"2020\":-0}],\"checksum\":\"x\"}", "{'stats-change':[]}", "{\"stats-change\"[]}",
            "\t\r\n{\"stats-change\":[],\"checksum\":\"x\"}\t\r\n", "x{}", "{\"stats-change\":[{\"2020\":5}],\"checksum\":\"x\"}\u0000",
            "{\"a\":1,\"a\":2,\"stats-change\":[],\"checksum\":\"x\"}", "[{\"stats-change\":[]}]",
            "{\"stats-change\":[{\"2020\":5}],\"stats-change\":[],\"checksum\":\"" + new SaltedMD5("local").hash("") + "\"}",
        };
        for (String b : bad) {
            parse(b);
        }
        String empty = new SaltedMD5("local").hash("");
        parse("{\"stats-change\":[],\"checksum\":\"" + empty + "\"}");
        parse("{\"checksum\":\"" + empty + "\",\"stats-change\":[]}");
        parse("{\"stats-change\":[{\"2020\":-0}],\"checksum\":\"" + new SaltedMD5("local").hash(Stats.getStat(2020).mapId + ",0,") + "\"}");
        parse("{\"stats-change\":[{\"5242880\":1, \"x\":2}],\"checksum\":\"" + new SaltedMD5("local").hash(Stats.getStat(5242880).mapId + ",1,") + "\"}");
        // Which field of an object comes first: only "2020" is a number, so the result says whether it was first.
        for (int size : new int[] {2, 3, 4, 5, 6, 7, 8, 12, 13, 14, 25}) {
            for (int at : new int[] {0, size / 2, size - 1}) {
                StringBuilder fields = new StringBuilder();
                for (int i = 0, k = 0; i < size; i++) {
                    fields.append(i == 0 ? "" : ",");
                    fields.append(i == at ? "\"2020\":5" : "\"k" + (k++ * 7) + "\":1");
                }
                parse("{\"stats-change\":[{" + fields + "}],\"checksum\":\"" + sum + "\"}");
            }
        }

        // The real PlayerStats and StatsSyncher: a first start awards and saves.
        deleteTree(base);
        File work = new File(base, "first");
        work.mkdirs();
        PlayerStats ps = new PlayerStats(new User("Steve", "-"), work);
        waitIdle(ps);
        ps.award(Stats.startGame, 1);
        ps.award(Stats.createWorld, 1);
        ps.award(Stats.walkOneCm, 1234);
        ps.award(Stats.walkOneCm, 66);
        ps.award(Achievements.openInventory, 1);
        ps.award(Achievements.mineWood, 1);
        ps.award(Stats.blockMined[17], 3);
        ps.award(Stats.itemCrafted[5], 4);
        ps.award(Stats.itemUsed[270], 9);
        ps.award(Stats.itemBroken[270], 1);
        ps.award(Stats.damageTaken, 7);
        ps.saveNow();
        File stats = new File(work, "stats");
        listing("first-listing", stats);
        byte[] unsent = read(new File(stats, "stats_steve_unsent.dat"));
        out.append("first-unsent ").append(hex(unsent)).append('\n');
        totals("first-totals", ps);

        // A second start, from the saved file, with a stats file beside it, under old names in the working folder.
        File second = new File(base, "second");
        second.mkdirs();
        Files.write(new File(second, "stats_Steve_unsent.dat").toPath(), unsent);
        String received = PlayerStats.toJson("Steve", "local", stats(2022, 2, 1000, 10, 5242880, 1, 2021, 3));
        out.append("second-received ").append(hex(received)).append('\n');
        Files.write(new File(second, "stats_Steve.dat").toPath(), received.getBytes(StandardCharsets.UTF_8));
        PlayerStats again = new PlayerStats(new User("Steve", "-"), second);
        waitIdle(again);
        again.tick();
        listing("second-listing", new File(second, "stats"));
        listing("second-work", second);
        totals("second-totals", again);
        again.award(Stats.jump, 5);
        again.award(Stats.walkOneCm, 100);
        again.saveNow();
        byte[] after = read(new File(new File(second, "stats"), "stats_steve_unsent.dat"));
        out.append("second-unsent ").append(hex(after)).append('\n');
        out.append("second-old ").append(hex(read(new File(new File(second, "stats"), "stats_steve_unsent.old"))))
            .append('\n');
        totals("second-after", again);
        deleteTree(base);
    }

    public static void main(String[] args) throws Exception {
        PrintStream stdout = System.out;
        PrintStream stderr = System.err;
        ByteArrayOutputStream startup = new ByteArrayOutputStream();
        System.setOut(new PrintStream(startup));
        System.setErr(new PrintStream(startup));
        Stats.init();
        System.setOut(stdout);
        System.setErr(stderr);
        useKeys();
        String mode = args.length > 0 ? args[0] : "registry";
        // The game prints as it goes ("Relocating ..."); only this program's lines go out.
        System.setOut(new PrintStream(java.io.OutputStream.nullOutputStream()));
        switch (mode) {
            case "registry" -> registry();
            case "formats" -> formats();
            case "files" -> files(new File(args.length > 1 ? args[1] : "target/statsref"));
            default -> throw new IllegalArgumentException("mode: registry, formats or files");
        }
        System.setOut(stdout);
        System.out.print(out);
        System.out.flush();
    }
}
