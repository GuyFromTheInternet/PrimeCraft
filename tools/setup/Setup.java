import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.nio.file.StandardCopyOption;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/**
 * Readies a RetroMCP workspace to build and run PrimeCraft, once RetroMCP has set it up and decompiled the client and
 * this repository's sources are in it. PrimeCraft runs on LWJGL 3 (the jars listed in {@code lwjgl.tsv} beside this
 * file), where b1.7.3, and so RetroMCP's setup, has LWJGL 2.
 *
 * <pre>
 * java tools/setup/Setup.java
 * </pre>
 *
 * Run it from the workspace root with Java 25, as RetroMCP is run. It
 * <ul>
 * <li>downloads LWJGL's jars for this system from Maven Central into libraries/, where RetroMCP keeps the libraries,
 * and checks each against its SHA-1. A jar that is already there and whole is kept.</li>
 * <li>changes conf/version.json, which RetroMCP compiles the game against: LWJGL 2 and JInput come out and LWJGL 3 goes
 * in, for every system, each natives jar for its own. The game is started from {@code net.minecraft.client.Minecraft},
 * which opens its own window, rather than through b1.7.3's applet. The first time, the file as RetroMCP wrote it is
 * kept as conf/version.json.lwjgl2.</li>
 * <li>sets source in options.cfg to {@value #JAVA}, the Java the game is built for, where RetroMCP's setup writes 8.
 * RetroMCP compiles with the Java that runs it, or with the JDK javahome there names.</li>
 * </ul>
 * Running it again changes nothing that is already right.
 */
public final class Setup {
    /** The class the game starts from. */
    static final String MAIN_CLASS = "net.minecraft.client.Minecraft";
    /** The Java the game is built for and runs on. */
    static final int JAVA = 25;
    private static final String MAVEN = "https://repo1.maven.org/maven2/";

    private Setup() {
    }

    public static void main(String[] args) throws Exception {
        if (args.length > 0) {
            fail("this takes no arguments: run it from the workspace root as java tools/setup/Setup.java");
        }

        Path root = Paths.get("").toAbsolutePath();
        Path manifestFile = root.resolve("conf/version.json");
        if (!Files.isDirectory(root.resolve("minecraft/src")) || !Files.isRegularFile(manifestFile)) {
            fail("run this from the workspace root, the folder with minecraft/src and conf/version.json in it, after RetroMCP's setup");
        }

        Table table = Table.read(root.resolve("tools/setup/lwjgl.tsv"));
        String system = currentSystem();
        int fetched = 0;
        int kept = 0;
        for (Jar jar : table.jars) {
            if (!jar.isFor(system)) {
                continue;
            }

            Path file = root.resolve("libraries").resolve(jar.path());
            if (Files.isRegularFile(file) && jar.matches(Files.readAllBytes(file))) {
                kept++;
                continue;
            }

            System.out.println("Downloading " + jar.fileName());
            byte[] data = download(MAVEN + jar.path());
            if (!jar.matches(data)) {
                fail(jar.fileName() + " from Maven Central is not the jar lwjgl.tsv lists (" + data.length + " bytes, SHA-1 " + sha1(data) + ")");
            }

            Files.createDirectories(file.getParent());
            Path part = file.resolveSibling(file.getFileName() + ".part");
            Files.write(part, data);
            Files.move(part, file, StandardCopyOption.REPLACE_EXISTING);
            fetched++;
        }

        System.out.printf(Locale.ROOT, "LWJGL %s for %s: %d jars downloaded, %d already there%n", table.version, system, fetched, kept);

        String before = new String(Files.readAllBytes(manifestFile), StandardCharsets.UTF_8);
        @SuppressWarnings("unchecked")
        Map<String, Object> manifest = (Map<String, Object>)Json.parse(before);
        Object listed = manifest.get("libraries");
        if (!(listed instanceof List)) {
            fail("conf/version.json has no list of libraries");
        }

        boolean lwjgl2 = false;
        List<Object> libraries = new ArrayList<>();
        for (Object library : (List<?>)listed) {
            Object name = library instanceof Map ? ((Map<?, ?>)library).get("name") : null;
            String coordinates = name instanceof String ? (String)name : "";
            if (coordinates.startsWith("org.lwjgl.lwjgl:")) {
                lwjgl2 = true;
            }

            if (!isReplaced(coordinates)) {
                libraries.add(library);
            }
        }

        for (Jar jar : table.jars) {
            libraries.add(jar.manifestEntry());
        }

        manifest.put("libraries", libraries);
        manifest.put("mainClass", MAIN_CLASS);
        String after = Json.write(manifest);
        if (after.equals(before)) {
            System.out.println("conf/version.json already uses LWJGL " + table.version);
        } else {
            Path original = root.resolve("conf/version.json.lwjgl2");
            if (lwjgl2 && !Files.exists(original)) {
                Files.copy(manifestFile, original);
            }

            Files.write(manifestFile, after.getBytes(StandardCharsets.UTF_8));
            System.out.println("conf/version.json now uses LWJGL " + table.version + " and starts the game from " + MAIN_CLASS);
        }

        String javaHome = setSource(root.resolve("options.cfg"));
        if (javaHome.isEmpty() && Runtime.version().feature() < JAVA) {
            System.out.println("RetroMCP compiles with the Java that runs it, and this is Java " + Runtime.version().feature()
                + ": run it with Java " + JAVA + ", or set javahome in options.cfg to a JDK " + JAVA);
        }

        System.out.println("Next: java -jar RetroMCP-Java-CLI.jar recompile");
    }

    /**
     * Sets source in RetroMCP's options.cfg to {@link #JAVA}, keeping every other line and the file's line endings.
     * Returns the file's javahome, empty when it names none.
     */
    private static String setSource(Path optionsFile) throws IOException {
        if (!Files.isRegularFile(optionsFile)) {
            fail("there is no options.cfg: run RetroMCP's setup first");
        }

        String before = new String(Files.readAllBytes(optionsFile), StandardCharsets.UTF_8);
        String newline = before.contains("\r\n") ? "\r\n" : "\n";
        StringBuilder after = new StringBuilder();
        boolean found = false;
        String javaHome = "";
        for (String line : before.split("\r?\n")) {
            if (line.startsWith("source=")) {
                line = "source=" + JAVA;
                found = true;
            } else if (line.startsWith("javahome=")) {
                javaHome = line.substring("javahome=".length()).trim();
            }

            after.append(line).append(newline);
        }

        if (!found) {
            after.append("source=").append(JAVA).append(newline);
        }

        if (after.toString().equals(before)) {
            System.out.println("options.cfg already has RetroMCP compile for Java " + JAVA);
        } else {
            Files.write(optionsFile, after.toString().getBytes(StandardCharsets.UTF_8));
            System.out.println("options.cfg now has RetroMCP compile for Java " + JAVA);
        }

        return javaHome;
    }

    /** Whether a library of RetroMCP's b1.7.3 is one LWJGL 3 replaces: LWJGL 2 and JInput, or an LWJGL 3 jar already listed. */
    private static boolean isReplaced(String coordinates) {
        return coordinates.startsWith("org.lwjgl.lwjgl:") || coordinates.startsWith("org.lwjgl:") || coordinates.startsWith("net.java.jinput:")
            || coordinates.startsWith("net.java.jutils:");
    }

    /** This computer's system, as Prism Launcher and lwjgl.tsv name systems: windows, linux or osx, then -arm64 on ARM. */
    private static String currentSystem() {
        String os = System.getProperty("os.name", "").toLowerCase(Locale.ROOT);
        String arch = System.getProperty("os.arch", "").toLowerCase(Locale.ROOT);
        String name = os.startsWith("windows") ? "windows" : os.startsWith("mac") || os.startsWith("darwin") ? "osx" : "linux";
        return arch.equals("aarch64") || arch.equals("arm64") ? name + "-arm64" : name;
    }

    private static byte[] download(String url) throws IOException {
        HttpURLConnection connection = (HttpURLConnection)new URL(url).openConnection();
        connection.setConnectTimeout(30000);
        connection.setReadTimeout(60000);
        connection.setRequestProperty("User-Agent", "PrimeCraft-Setup");
        int status = connection.getResponseCode();
        if (status != HttpURLConnection.HTTP_OK) {
            throw new IOException(url + " answered " + status);
        }

        try (InputStream in = connection.getInputStream()) {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buffer = new byte[65536];
            int read;
            while ((read = in.read(buffer)) > 0) {
                out.write(buffer, 0, read);
            }

            return out.toByteArray();
        }
    }

    static String sha1(byte[] data) {
        try {
            StringBuilder hex = new StringBuilder();
            for (byte b : MessageDigest.getInstance("SHA-1").digest(data)) {
                hex.append(String.format(Locale.ROOT, "%02x", b));
            }

            return hex.toString();
        } catch (NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
    }

    private static void fail(String message) {
        System.err.println("error: " + message);
        System.exit(1);
    }

    /** lwjgl.tsv: LWJGL's version and its jars. */
    static final class Table {
        final String version;
        final List<Jar> jars;

        private Table(String version, List<Jar> jars) {
            this.version = version;
            this.jars = jars;
        }

        static Table read(Path file) throws IOException {
            String version = null;
            List<Jar> jars = new ArrayList<>();
            int number = 0;
            for (String line : Files.readAllLines(file, StandardCharsets.UTF_8)) {
                number++;
                if (line.trim().isEmpty() || line.startsWith("#")) {
                    continue;
                }

                String[] cells = line.trim().split("\\s+");
                if (cells.length == 2 && cells[0].equals("version")) {
                    version = cells[1];
                } else if (cells.length == 5 && version != null) {
                    jars.add(new Jar(version, cells[0], cells[1].equals("-") ? null : cells[1], cells[2].equals("-") ? null : cells[2], cells[3], Long.parseLong(cells[4])));
                } else {
                    throw new IOException(file + " line " + number + ": expected the version, then module, classifier, system, SHA-1 and size");
                }
            }

            if (jars.isEmpty()) {
                throw new IOException(file + " lists no jars");
            }

            return new Table(version, jars);
        }
    }

    /** One of LWJGL's jars: a module's classes, or its natives for one system. */
    static final class Jar {
        final String version;
        final String module;
        /** natives-windows and the like; null for the classes. */
        final String classifier;
        /** The system the natives are for, as Prism Launcher names it (windows-arm64 and the like); null for every system. */
        final String system;
        final String sha1;
        final long size;

        Jar(String version, String module, String classifier, String system, String sha1, long size) {
            this.version = version;
            this.module = module;
            this.classifier = classifier;
            this.system = system;
            this.sha1 = sha1;
            this.size = size;
        }

        String fileName() {
            return this.module + "-" + this.version + (this.classifier == null ? "" : "-" + this.classifier) + ".jar";
        }

        /** Where the jar is in a Maven repository, and so in RetroMCP's libraries/. */
        String path() {
            return "org/lwjgl/" + this.module + "/" + this.version + "/" + this.fileName();
        }

        /** The system without its processor: windows, linux or osx; null for every system. */
        String family() {
            return this.system == null ? null : this.system.split("-")[0];
        }

        /** Whether the jar is needed on a computer of the given system: the classes and the natives for its family. */
        boolean isFor(String system) {
            return this.system == null || this.family().equals(system.split("-")[0]);
        }

        boolean matches(byte[] data) {
            return data.length == this.size && sha1(data).equals(this.sha1);
        }

        /**
         * The jar as a library of conf/version.json, in the form of Mojang's own manifests since 1.19: natives jars sit on
         * the class path, each allowed on its system's family, and LWJGL picks the one for the processor.
         */
        Map<String, Object> manifestEntry() {
            Map<String, Object> artifact = new LinkedHashMap<>();
            artifact.put("path", this.path());
            artifact.put("sha1", this.sha1);
            artifact.put("size", new Json.Number(Long.toString(this.size)));
            artifact.put("url", MAVEN + this.path());
            Map<String, Object> downloads = new LinkedHashMap<>();
            downloads.put("artifact", artifact);
            Map<String, Object> library = new LinkedHashMap<>();
            library.put("downloads", downloads);
            library.put("name", "org.lwjgl:" + this.module + ":" + this.version + (this.classifier == null ? "" : ":" + this.classifier));
            if (this.system != null) {
                Map<String, Object> os = new LinkedHashMap<>();
                os.put("name", this.family());
                Map<String, Object> rule = new LinkedHashMap<>();
                rule.put("action", "allow");
                rule.put("os", os);
                List<Object> rules = new ArrayList<>();
                rules.add(rule);
                library.put("rules", rules);
            }

            return library;
        }
    }

    /**
     * Just enough JSON for conf/version.json: objects keep their order, numbers keep their digits, and the file is written
     * back two spaces to a level.
     */
    static final class Json {
        /** A number, as it was written. */
        static final class Number {
            final String text;

            Number(String text) {
                this.text = text;
            }
        }

        /** JSON's null, which a map cannot tell from a missing key. */
        static final Object NULL = new Object();

        private final String text;
        private int at;

        private Json(String text) {
            this.text = text;
        }

        static Object parse(String text) throws IOException {
            Json json = new Json(text);
            Object value = json.value();
            json.space();
            if (json.at < text.length()) {
                throw json.error("more after the value");
            }

            return value;
        }

        private Object value() throws IOException {
            this.space();
            if (this.at >= this.text.length()) {
                throw this.error("a value");
            }

            char c = this.text.charAt(this.at);
            if (c == '{') {
                this.at++;
                Map<String, Object> object = new LinkedHashMap<>();
                this.space();
                if (this.take('}')) {
                    return object;
                }

                do {
                    this.space();
                    if (this.at >= this.text.length() || this.text.charAt(this.at) != '"') {
                        throw this.error("a key");
                    }

                    String key = this.string();
                    this.space();
                    if (!this.take(':')) {
                        throw this.error("':'");
                    }

                    object.put(key, this.value());
                    this.space();
                } while (this.take(','));

                if (!this.take('}')) {
                    throw this.error("',' or '}'");
                }

                return object;
            } else if (c == '[') {
                this.at++;
                List<Object> array = new ArrayList<>();
                this.space();
                if (this.take(']')) {
                    return array;
                }

                do {
                    array.add(this.value());
                    this.space();
                } while (this.take(','));

                if (!this.take(']')) {
                    throw this.error("',' or ']'");
                }

                return array;
            } else if (c == '"') {
                return this.string();
            } else if (this.text.startsWith("true", this.at)) {
                this.at += 4;
                return Boolean.TRUE;
            } else if (this.text.startsWith("false", this.at)) {
                this.at += 5;
                return Boolean.FALSE;
            } else if (this.text.startsWith("null", this.at)) {
                this.at += 4;
                return NULL;
            } else if (c == '-' || c >= '0' && c <= '9') {
                int start = this.at;
                while (this.at < this.text.length() && "+-0123456789.eE".indexOf(this.text.charAt(this.at)) >= 0) {
                    this.at++;
                }

                return new Number(this.text.substring(start, this.at));
            } else {
                throw this.error("a value");
            }
        }

        private String string() throws IOException {
            this.at++;
            StringBuilder out = new StringBuilder();
            while (this.at < this.text.length()) {
                char c = this.text.charAt(this.at++);
                if (c == '"') {
                    return out.toString();
                }

                if (c != '\\') {
                    out.append(c);
                    continue;
                }

                if (this.at >= this.text.length()) {
                    break;
                }

                char e = this.text.charAt(this.at++);
                switch (e) {
                    case 'b': out.append('\b'); break;
                    case 'f': out.append('\f'); break;
                    case 'n': out.append('\n'); break;
                    case 'r': out.append('\r'); break;
                    case 't': out.append('\t'); break;
                    case 'u':
                        if (this.at + 4 > this.text.length()) {
                            throw this.error("four hex digits");
                        }

                        out.append((char)Integer.parseInt(this.text.substring(this.at, this.at + 4), 16));
                        this.at += 4;
                        break;
                    default: out.append(e);
                }
            }

            throw this.error("the end of the string");
        }

        private void space() {
            while (this.at < this.text.length() && Character.isWhitespace(this.text.charAt(this.at))) {
                this.at++;
            }
        }

        private boolean take(char c) {
            if (this.at < this.text.length() && this.text.charAt(this.at) == c) {
                this.at++;
                return true;
            }

            return false;
        }

        private IOException error(String expected) {
            return new IOException("conf/version.json: expected " + expected + " at character " + this.at);
        }

        static String write(Object value) {
            StringBuilder out = new StringBuilder();
            write(out, value, "");
            return out.append('\n').toString();
        }

        private static void write(StringBuilder out, Object value, String indent) {
            if (value instanceof Map) {
                Map<?, ?> object = (Map<?, ?>)value;
                if (object.isEmpty()) {
                    out.append("{}");
                    return;
                }

                out.append("{\n");
                int left = object.size();
                for (Map.Entry<?, ?> entry : object.entrySet()) {
                    out.append(indent).append("  ");
                    quote(out, entry.getKey().toString());
                    out.append(": ");
                    write(out, entry.getValue(), indent + "  ");
                    out.append(--left > 0 ? ",\n" : "\n");
                }

                out.append(indent).append('}');
            } else if (value instanceof List) {
                List<?> array = (List<?>)value;
                if (array.isEmpty()) {
                    out.append("[]");
                    return;
                }

                out.append("[\n");
                for (int i = 0; i < array.size(); i++) {
                    out.append(indent).append("  ");
                    write(out, array.get(i), indent + "  ");
                    out.append(i + 1 < array.size() ? ",\n" : "\n");
                }

                out.append(indent).append(']');
            } else if (value instanceof String) {
                quote(out, (String)value);
            } else if (value instanceof Number) {
                out.append(((Number)value).text);
            } else if (value == NULL) {
                out.append("null");
            } else {
                out.append(value);
            }
        }

        private static void quote(StringBuilder out, String text) {
            out.append('"');
            for (int i = 0; i < text.length(); i++) {
                char c = text.charAt(i);
                if (c == '"' || c == '\\') {
                    out.append('\\').append(c);
                } else if (c == '\n') {
                    out.append("\\n");
                } else if (c == '\r') {
                    out.append("\\r");
                } else if (c == '\t') {
                    out.append("\\t");
                } else if (c < 0x20) {
                    out.append(String.format(Locale.ROOT, "\\u%04x", (int)c));
                } else {
                    out.append(c);
                }
            }

            out.append('"');
        }
    }
}
