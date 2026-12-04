import java.awt.image.BufferedImage;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.Enumeration;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import java.util.function.Predicate;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;
import java.util.zip.ZipOutputStream;
import javax.imageio.ImageIO;

/**
 * Packages a PrimeCraft release from RetroMCP's build of the client.
 *
 * <pre>
 * java tools/release/Release.java &lt;version&gt; [--no-build] [--merge &lt;vanilla b1.7.3 client jar&gt;]
 * </pre>
 *
 * Run it from the workspace root with Java 17, which RetroMCP needs. It first runs RetroMCP's full build (skip that
 * with --no-build), which reobfuscates every class to vanilla b1.7.3's names. The jar mod carries every class, not
 * only the changed ones: Mojang's unchanged classes mixed with rebuilt ones broke falling sand, flowing water and
 * levers. Then it writes, in build/release/:
 * <ul>
 * <li>PrimeCraft-&lt;version&gt;.jar: the jar mod, applied over the vanilla b1.7.3 client jar;</li>
 * <li>PrimeCraft-&lt;version&gt;-PrismLauncher-MultiMC.zip: an instance for Prism Launcher or MultiMC: b1.7.3 with the jar
 * mod installed, as the launchers' "Add to Minecraft.jar" installs one;</li>
 * <li>with --merge, minecraft-merged.jar: the given vanilla jar with the jar mod applied the way the launchers apply
 * it, to test the release with, for example in the harness (HARNESS_GAME_JAR).</li>
 * </ul>
 */
public final class Release {
    private static final String NAME = "PrimeCraft";
    private static final String HOME = "https://github.com/GuyFromTheInternet/PrimeCraft";
    /** The b1.7.3 client jar that Prism Launcher and MultiMC download, as their metadata names it. */
    private static final String VANILLA_SHA1 = "43db9b498cb67058d2e12d394e6507722e71bb45";
    /** The LWJGL 2 version that both launchers' metadata pairs with b1.7.3. */
    private static final String LWJGL = "2.9.4-nightly-20150209";
    /** Names the jar mod inside the instance. It is the same in every release. */
    private static final String JARMOD = UUID.nameUUIDFromBytes((NAME + " jar mod").getBytes(StandardCharsets.UTF_8)).toString();
    private static final String ICON_KEY = "primecraft";
    private static final String ICON_TEXTURE = "minecraft/src/textures/blocks/brick_cream_band.png";

    private Release() {
    }

    public static void main(String[] args) throws Exception {
        String version = null;
        boolean build = true;
        Path vanilla = null;
        for (int i = 0; i < args.length; i++) {
            if (args[i].equals("--no-build")) {
                build = false;
            } else if (args[i].equals("--merge") && i + 1 < args.length) {
                vanilla = Paths.get(args[++i]);
            } else if (version == null && args[i].matches("[0-9]+(\\.[0-9]+)*([-+][0-9A-Za-z.-]+)?")) {
                version = args[i];
            } else {
                usage("unexpected argument '" + args[i] + "'");
            }
        }
        if (version == null) {
            usage("give the release version, such as 1.0.0");
        }

        Path root = Paths.get("").toAbsolutePath();
        if (!Files.isDirectory(root.resolve("minecraft/src"))) {
            fail("run this from the workspace root, the folder with minecraft/src in it");
        }
        Path out = root.resolve("build/release");
        Files.createDirectories(out);
        Path built = root.resolve("build/minecraft.jar");
        if (build) {
            retroMcpBuild(root, built, out.resolve("retromcp-build.log"));
        } else if (!Files.isRegularFile(built)) {
            fail("there is no build/minecraft.jar: run without --no-build, or run RetroMCP's build with fullbuild=true first");
        }

        Path jar = out.resolve(NAME + "-" + version + ".jar");
        try (ZipOutputStream copy = new ZipOutputStream(Files.newOutputStream(jar))) {
            copyEntries(built, copy, new HashSet<>(), name -> !name.startsWith("META-INF/"));
        }
        System.out.println(describe(jar));

        Path instance = out.resolve(NAME + "-" + version + "-PrismLauncher-MultiMC.zip");
        writeInstance(instance, version, jar, root.resolve(ICON_TEXTURE));
        System.out.println(root.relativize(instance) + ": Prism Launcher / MultiMC instance");

        if (vanilla != null) {
            Path merged = out.resolve("minecraft-merged.jar");
            merge(vanilla, jar, merged);
            System.out.println(root.relativize(merged) + ": " + vanilla + " with the jar mod applied (for testing only)");
        }
    }

    /** Runs RetroMCP's full build, with its output in a log, and checks that it wrote the client jar. */
    private static void retroMcpBuild(Path root, Path built, Path log) throws IOException, InterruptedException {
        if (!Files.isRegularFile(root.resolve("RetroMCP-Java-CLI.jar"))) {
            fail("RetroMCP-Java-CLI.jar is not in the workspace root");
        }
        Path options = root.resolve("options.cfg");
        if (Files.isRegularFile(options)) {
            String cfg = new String(Files.readAllBytes(options), StandardCharsets.UTF_8);
            if (cfg.contains("fullbuild=false")) {
                Files.write(options, cfg.replace("fullbuild=false", "fullbuild=true").getBytes(StandardCharsets.UTF_8));
                System.out.println("Set fullbuild=true in options.cfg");
            }
        }
        System.out.println("Running RetroMCP's build (output in " + root.relativize(log) + ")...");
        long start = System.currentTimeMillis();
        String java = ProcessHandle.current().info().command().orElse("java");
        Process process = new ProcessBuilder(java, "-jar", "RetroMCP-Java-CLI.jar", "build")
            .directory(root.toFile())
            .redirectErrorStream(true)
            .redirectOutput(log.toFile())
            .start();
        int code = process.waitFor();
        // RetroMCP can report a failed build and still exit with 0, so the zip's time is checked as well.
        if (code != 0 || !Files.isRegularFile(built) || Files.getLastModifiedTime(built).toMillis() < start - 2000) {
            List<String> lines = Files.readAllLines(log, StandardCharsets.UTF_8);
            lines.subList(0, Math.max(0, lines.size() - 30)).clear();
            lines.forEach(System.err::println);
            fail("RetroMCP's build failed (exit code " + code + "); its full output is in " + log);
        }
    }

    /** Checks that a jar mod looks like one and says what is in it. */
    private static String describe(Path jar) throws IOException {
        int classes = 0;
        int textures = 0;
        try (ZipFile zip = new ZipFile(jar.toFile())) {
            Enumeration<? extends ZipEntry> entries = zip.entries();
            while (entries.hasMoreElements()) {
                String name = entries.nextElement().getName();
                if (name.startsWith("META-INF/")) {
                    fail(jar + " has " + name + ": a jar mod must not carry META-INF");
                }
                if (name.endsWith(".class")) {
                    classes++;
                } else if (name.startsWith("textures/") && name.endsWith(".png")) {
                    textures++;
                }
            }
        }
        if (classes == 0) {
            fail(jar + " has no classes");
        }
        return String.format("%s: jar mod, %d classes, %d textures, %d KB", jar.getFileName(), classes, textures, Files.size(jar) / 1024);
    }

    /**
     * Writes an instance zip that Prism Launcher and MultiMC import: b1.7.3 with LWJGL 2, and the jar mod as a local
     * component, laid out like the "Add to Minecraft.jar" button lays one out (jarmods/ and patches/).
     */
    private static void writeInstance(Path zip, String version, Path jarMod, Path iconTexture) throws IOException {
        String uid = "org.multimc.jarmod." + JARMOD;
        String component = NAME + "-" + version + " (jar mod)";
        Map<String, byte[]> files = new LinkedHashMap<>();
        files.put("instance.cfg", text(
            "InstanceType=OneSix",
            "name=" + NAME + " " + version,
            "iconKey=" + ICON_KEY,
            "notes=" + NAME + " " + version + " for Minecraft Beta 1.7.3: " + HOME));
        files.put("mmc-pack.json", text(
            "{",
            "    \"components\": [",
            "        {",
            "            \"cachedName\": \"LWJGL 2\",",
            "            \"cachedVersion\": " + quote(LWJGL) + ",",
            "            \"cachedVolatile\": true,",
            "            \"dependencyOnly\": true,",
            "            \"uid\": \"org.lwjgl\",",
            "            \"version\": " + quote(LWJGL),
            "        },",
            "        {",
            "            \"cachedName\": \"Minecraft\",",
            "            \"cachedRequires\": [",
            "                {",
            "                    \"suggests\": " + quote(LWJGL) + ",",
            "                    \"uid\": \"org.lwjgl\"",
            "                }",
            "            ],",
            "            \"cachedVersion\": \"b1.7.3\",",
            "            \"important\": true,",
            "            \"uid\": \"net.minecraft\",",
            "            \"version\": \"b1.7.3\"",
            "        },",
            "        {",
            "            \"cachedName\": " + quote(component) + ",",
            "            \"uid\": " + quote(uid),
            "        }",
            "    ],",
            "    \"formatVersion\": 1",
            "}"));
        files.put("patches/", null);
        files.put("patches/" + uid + ".json", text(
            "{",
            "    \"formatVersion\": 1,",
            "    \"jarMods\": [",
            "        {",
            "            \"MMC-displayname\": " + quote(NAME + "-" + version) + ",",
            "            \"MMC-filename\": " + quote(JARMOD + ".jar") + ",",
            "            \"MMC-hint\": \"local\",",
            "            \"name\": " + quote("org.multimc.jarmods:" + JARMOD + ":1"),
            "        }",
            "    ],",
            "    \"name\": " + quote(component) + ",",
            "    \"uid\": " + quote(uid),
            "}"));
        files.put("jarmods/", null);
        files.put("jarmods/" + JARMOD + ".jar", Files.readAllBytes(jarMod));
        files.put(ICON_KEY + ".png", icon(iconTexture, 64));

        try (ZipOutputStream out = new ZipOutputStream(Files.newOutputStream(zip))) {
            for (Map.Entry<String, byte[]> file : files.entrySet()) {
                out.putNextEntry(new ZipEntry(file.getKey()));
                if (file.getValue() != null) {
                    out.write(file.getValue());
                }
                out.closeEntry();
            }
        }
    }

    /** Applies a jar mod to a client jar as the launchers do: the mod's files win, and META-INF is left out. */
    private static void merge(Path vanilla, Path jarMod, Path target) throws IOException {
        String sha1 = sha1(vanilla);
        if (!sha1.equals(VANILLA_SHA1)) {
            System.out.println("warning: " + vanilla + " is not the b1.7.3 client the launchers download (its SHA-1 is " + sha1 + ")");
        }
        Set<String> added = new HashSet<>();
        try (ZipOutputStream out = new ZipOutputStream(Files.newOutputStream(target))) {
            copyEntries(jarMod, out, added, name -> true);
            copyEntries(vanilla, out, added, name -> !name.contains("META-INF"));
        }
    }

    private static void copyEntries(Path from, ZipOutputStream out, Set<String> added, Predicate<String> keep) throws IOException {
        try (ZipFile zip = new ZipFile(from.toFile())) {
            Enumeration<? extends ZipEntry> entries = zip.entries();
            while (entries.hasMoreElements()) {
                ZipEntry entry = entries.nextElement();
                if (!keep.test(entry.getName()) || !added.add(entry.getName())) {
                    continue;
                }
                out.putNextEntry(new ZipEntry(entry.getName()));
                try (InputStream in = zip.getInputStream(entry)) {
                    in.transferTo(out);
                }
                out.closeEntry();
            }
        }
    }

    /** The texture scaled up without smoothing, for the instance's icon. */
    private static byte[] icon(Path texture, int size) throws IOException {
        BufferedImage image = ImageIO.read(texture.toFile());
        if (image == null) {
            fail("cannot read " + texture);
        }
        BufferedImage icon = new BufferedImage(size, size, BufferedImage.TYPE_INT_ARGB);
        for (int y = 0; y < size; y++) {
            for (int x = 0; x < size; x++) {
                icon.setRGB(x, y, image.getRGB(x * image.getWidth() / size, y * image.getHeight() / size));
            }
        }
        ByteArrayOutputStream png = new ByteArrayOutputStream();
        ImageIO.write(icon, "png", png);
        return png.toByteArray();
    }

    private static String sha1(Path file) throws IOException {
        try {
            byte[] digest = MessageDigest.getInstance("SHA-1").digest(Files.readAllBytes(file));
            StringBuilder hex = new StringBuilder();
            for (byte b : digest) {
                hex.append(String.format("%02x", b));
            }
            return hex.toString();
        } catch (NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
    }

    private static byte[] text(String... lines) {
        return (String.join("\n", lines) + "\n").getBytes(StandardCharsets.UTF_8);
    }

    /** A JSON string. The values here are names and versions, so only quotes and backslashes need escaping. */
    private static String quote(String value) {
        return '"' + value.replace("\\", "\\\\").replace("\"", "\\\"") + '"';
    }

    private static void usage(String problem) {
        System.err.println("Release: " + problem);
        System.err.println("usage: java tools/release/Release.java <version> [--no-build] [--merge <vanilla b1.7.3 client jar>]");
        System.exit(64);
    }

    private static void fail(String problem) {
        System.err.println("Release: " + problem);
        System.exit(1);
    }
}
