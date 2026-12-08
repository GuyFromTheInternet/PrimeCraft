import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.PrintStream;
import java.io.Reader;
import java.nio.charset.StandardCharsets;
import java.util.Map;
import java.util.Properties;
import java.util.TreeSet;
import net.minecraft.client.locale.Language;
import net.minecraft.locale.I18n;

/**
 * Prints reference data for the language parity test (crates/world/tests/locale_parity.rs): every key of every
 * language file, looked up in every language the way the game looks it up, from the Java game's classes.
 *
 *   JAVA="C:/Program Files/Java/jdk-25/bin/java.exe"
 *   CP="D:/Downoloads/MinecraftMod/minecraft/bin;D:/Downoloads/MinecraftMod/minecraft/jars/deobfuscated.jar"
 *   "$JAVA" -Duser.language=en -Duser.country=US -cp "$CP" tools/java-ref/LangRef.java | gzip -9n > crates/world/tests/data/locale.txt.gz.new
 *
 * (then rename the .new file over the old one). The classpath is the game's own: PrimeCraft's language files come from
 * minecraft/bin, b1.7.3's stats_US.lang from the jar after it.
 *
 * Lines, tab-separated, with \t, \n, \r and \\ escaped:
 *   languages <code> <name>                        each of getLanguages(), in order
 *   language <code> <getLanguage() after setLanguage(code)>
 *   key <key> <get> <has> <getElementName> <get(key, "A", "B", "C", "D") or "!" and the exception>
 *   container <name> <containerName(name)>
 *   format <pattern> <String.format(pattern, "x", "yy") or "!" and the exception>
 *   language-set <code> <getLanguage()>         setLanguage of an unknown code
 */
public class LangRef {
    static PrintStream out;

    public static void main(String[] args) throws Exception {
        out = new PrintStream(System.out, true, StandardCharsets.UTF_8);
        Language language = Language.getInstance();
        Map<String, String> languages = language.getLanguages();
        for (Map.Entry<String, String> e : languages.entrySet()) {
            print("languages", e.getKey(), e.getValue());
        }

        TreeSet<String> keys = new TreeSet<>();
        for (String file : new String[]{"en_US", "stats_US", "ru_RU"}) {
            keys.addAll(read("/lang/" + file + ".lang").stringPropertyNames());
        }
        // Keys no file has: they read as themselves, formatted as themselves.
        keys.add("no.such.key");
        keys.add("");
        keys.add("%s missing %s");
        keys.add("tile.nothing");

        for (String code : languages.keySet()) {
            language.setLanguage(code);
            print("language", code, language.getLanguage());
            for (String key : keys) {
                String formatted;
                try {
                    formatted = I18n.get(key, "A", "B", "C", "D");
                } catch (RuntimeException e) {
                    formatted = "!" + e.getClass().getSimpleName();
                }
                print("key", key, I18n.get(key), String.valueOf(language.has(key)), language.getElementName(key), formatted);
            }

            for (String name : new String[]{"Inventory", "Crafting", "Chest", "Large chest", "Furnace", "Trap", "Minecart", "Box", "chest"}) {
                print("container", name, I18n.containerName(name));
            }
        }

        String[] patterns = {
            "%s", "%s and %s", "%2$s %1$s", "%1$s %s %<s", "%sx", "[%5s]", "[%-5s]", "%.1s", "%S", "%b", "%h", "%%", "%5%",
            "100% accurate", "end %", "%q", "%d", "%s %s %s", "%<s", "%05s", "%-s", "%.2%", "%-%", "%#s", "%+s", "%,s",
            "%(s", "% s", "%c", "%f", "%tY", "%0$s", "%3$s", "%n", "%-5n", "%.s", "%1$-4s|", "%10.3S|"
        };
        for (String p : patterns) {
            String result;
            try {
                result = String.format(p, "x", "yy");
            } catch (RuntimeException e) {
                result = "!" + e.getClass().getSimpleName();
            }
            print("format", p, result);
        }

        language.setLanguage("xx_XX");
        print("language-set", "xx_XX", language.getLanguage());
        language.setLanguage(Language.DEFAULT);
    }

    static Properties read(String path) throws Exception {
        Properties p = new Properties();
        try (InputStream in = LangRef.class.getResourceAsStream(path); Reader r = new InputStreamReader(in, "UTF-8")) {
            p.load(r);
        }
        return p;
    }

    static void print(String... fields) {
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < fields.length; i++) {
            if (i > 0) {
                sb.append('\t');
            }
            sb.append(escape(fields[i]));
        }
        out.print(sb.append('\n'));
    }

    static String escape(String s) {
        return s.replace("\\", "\\\\").replace("\t", "\\t").replace("\n", "\\n").replace("\r", "\\r");
    }
}
