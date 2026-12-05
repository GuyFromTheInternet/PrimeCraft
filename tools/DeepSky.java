import java.awt.Color;
import java.awt.Font;
import java.awt.Graphics2D;
import java.awt.RenderingHints;
import java.awt.image.BufferedImage;
import java.io.BufferedOutputStream;
import java.io.BufferedReader;
import java.io.DataOutputStream;
import java.io.IOException;
import java.io.PrintWriter;
import java.net.URI;
import java.net.URLEncoder;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.time.Duration;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Comparator;
import java.util.HashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import javax.imageio.ImageIO;

/**
 * Makes the deep sky's data: the galaxies, star clusters and nebulae, each where it is, as big as it is and looking as
 * it does in a photograph of the whole sky, for the game to draw among the stars.
 *
 * <pre>
 * java tools/DeepSky.java &lt;sources dir&gt; &lt;output dir&gt;
 * </pre>
 *
 * <p>The sources dir holds:
 * <ul>
 * <li>NGC.csv and addendum.csv: OpenNGC (Mattia Verga, https://github.com/mattiaverga/OpenNGC), every NGC and IC
 * object and the famous ones besides (the Pleiades, the Hyades, the Large Magellanic Cloud...), with their positions,
 * sizes, magnitudes and their Messier numbers.</li>
 * <li>caldwell.txt: the Caldwell numbers, one per line with the OpenNGC name.</li>
 * <li>hip_main_v8.tsv: the Hipparcos stars to magnitude 8, as tools/SkyData.java takes them. The game draws these
 * itself, so they are taken out of the pictures.</li>
 * </ul>
 * Each object's picture is cut from Axel Mellinger's colour panorama of the whole sky by CDS's hips2fits service and
 * kept in the sources dir under deep-sky/, so it is only fetched once.
 *
 * <p>The objects are every Messier and Caldwell object, every object with a name of its own, every one brighter than
 * magnitude 10, and every nebula a third of a degree across or more; one that lies inside a much bigger one (a cluster in
 * the Large Magellanic Cloud, M43 by the Orion Nebula) is drawn as part of the bigger one's picture. A picture has the
 * catalogue's stars taken out of it (as far as each star's glow reaches in the photo, which was measured) and, unless
 * it is of a star cluster, the faint stars too (a median over a few of the photo's pixels), and then the sky round the
 * object, a plane fitted to it, and it is cut to the object's own outline. A star cluster is drawn as a smooth glow in
 * the photo's colour for it, the light of its stars too faint for the catalogue. A galaxy or globular cluster the photo
 * does not show is drawn as a soft spot of its size; a small nebula it does not show is left out, too faint to see.
 *
 * <p>How bright an object is drawn comes from its magnitude, as for the stars, and how far it spreads: the same light
 * over more of the sky is fainter in each part of it, though less than in proportion, the eye making more of a faint
 * glow the bigger it is. A star cluster's magnitude counts its bright stars, which the game draws as stars, so only the
 * rest of its light is drawn (a twentieth to a quarter of it). A nebula's magnitude often counts the stars in it or
 * lighting it too, so it is drawn no brighter than the photo shows it, by a fit of magnitude to the light in the
 * pictures.
 *
 * <p>It writes into &lt;output dir&gt;/sky:
 * <ul>
 * <li>deep_sky.dat: a big-endian int, the version (1); an int, the number of objects; then for each, its OpenNGC name,
 * the name it is shown by and the names it is found by (comma-separated), as modified UTF-8 strings; a byte, its kind
 * (see KINDS); its right ascension and declination, its length and width in degrees, the angle of its length from
 * north through east and its magnitude, as floats; a byte, the sheet its picture is on (0 the small, 1 the large, -1
 * none, for one drawn as part of another); a short, its place on the sheet; the width of sky its picture covers, in
 * degrees; and how bright its picture is drawn, as floats.</li>
 * <li>deep_sky_small.png and deep_sky_large.png: the pictures, 64 and 256 pixels square, side by side in rows of 32
 * and 8, north up and east to the left as in the sky, each the light of the object over the sky round it, as a share
 * of its brightest, stored with the sRGB curve.</li>
 * </ul>
 * and, for checking them by eye, sheets in &lt;sources dir&gt;/deep-sky-review/ of each object's photo, its picture,
 * and the picture as the game's sky pixels show it.
 */
public final class DeepSky {
    /** The kinds of object, as the file numbers them. */
    static final String[] KINDS = {"galaxy", "globular cluster", "open cluster", "nebula", "planetary nebula", "supernova remnant", "galaxy group", "stars"};
    private static final int GALAXY = 0;
    private static final int GLOBULAR = 1;
    private static final int OPEN = 2;
    private static final int NEBULA = 3;
    private static final int PLANETARY = 4;
    private static final int REMNANT = 5;
    private static final int GROUP = 6;
    private static final int STARS = 7;
    /** How wide one of the sky's pixels is at the normal field of view, in degrees: 540 of them over 70 degrees. */
    private static final double SKY_PIXEL = 70.0 / 540.0;
    private static final int SMALL = 64;
    private static final int LARGE = 256;
    private static final int SMALL_ROW = 32;
    private static final int LARGE_ROW = 8;
    /** Pictures wider than this, in degrees, go on the large sheet. */
    private static final double LARGE_FROM = 2.5;
    /** The least width a picture covers, so that even a tiny object's light can be spread smoothly over sky pixels. */
    private static final double LEAST_TILE = 0.4;
    /** How far a picture reaches past the object, as a share of its length. */
    private static final double TILE_MARGIN = 1.8;
    /** Where the outline starts to fade, and where it has gone, as elliptical radii. */
    private static final double EDGE_IN = 1.0;
    private static final double EDGE_OUT = 1.3;
    /** How bright the objects are drawn: their light against that of a star of the same magnitude (see brightness). */
    private static final double STRENGTH = 1.8;
    /** The least that an object's brightest sky pixel is drawn at, so that even the faintest can be found. */
    private static final double FAINTEST_PEAK = 0.02;
    private static final String SURVEY = "CDS/P/Mellinger/color";
    /** The photo's own pixel, in degrees: 36 seconds of arc. */
    private static final double SURVEY_PIXEL = 0.01;

    public static void main(String[] args) throws Exception {
        if (args.length != 2) {
            System.err.println("usage: java tools/DeepSky.java <sources dir> <output dir>");
            System.exit(2);
        }

        Path sources = Paths.get(args[0]);
        Path out = Paths.get(args[1]).resolve("sky");
        Files.createDirectories(out);
        List<Thing> things = readCatalogue(sources);
        nest(things);
        List<Star> stars = readStars(sources.resolve("hip_main_v8.tsv"));
        List<Thing> drawn = new ArrayList<>();
        for (Thing t : things) {
            if (t.parent == null && t.kind >= 0) {
                drawn.add(t);
            }
        }

        System.out.println(things.size() + " objects, " + drawn.size() + " drawn with pictures of their own");
        fetchAll(drawn, sources.resolve("deep-sky"));
        ExecutorService pool = Executors.newFixedThreadPool(Math.max(1, Runtime.getRuntime().availableProcessors() - 1));
        List<Future<?>> work = new ArrayList<>();
        for (Thing t : drawn) {
            work.add(pool.submit(() -> {
                try {
                    process(t, sources.resolve("deep-sky"), stars);
                } catch (IOException e) {
                    throw new RuntimeException(t.id, e);
                }
            }));
        }

        for (Future<?> f : work) {
            f.get();
        }

        pool.shutdown();
        List<Thing> faint = new ArrayList<>();
        for (Thing t : drawn) {
            if (t.picture == null) {
                faint.add(t);
            }
        }

        drawn.removeAll(faint);
        System.out.println(faint.size() + " nebulae left out, too faint for the photo: " + faint.stream().map(Thing::label).reduce((a, b) -> a + ", " + b).orElse("none"));
        estimateMagnitudes(drawn);
        for (Thing t : drawn) {
            brightness(t);
        }

        writeSheets(drawn, out);
        writeData(things, out.resolve("deep_sky.dat"));
        review(drawn, sources.resolve("deep-sky"), sources.resolve("deep-sky-review"));
        System.out.println("Wrote " + out.resolve("deep_sky.dat") + ", deep_sky_small.png and deep_sky_large.png");
    }

    // ---------------------------------------------------------------- the catalogue

    static final class Thing {
        String id;
        String type;
        int kind;
        double rightAscension;
        double declination;
        /** Length and width in arcminutes, and the angle of the length from north through east. */
        double major;
        double minor;
        double angle;
        double magnitude = Double.NaN;
        boolean magnitudeGuessed;
        String common = "";
        int messier;
        final List<Integer> caldwell = new ArrayList<>();
        final Set<String> aliases = new LinkedHashSet<>();
        Thing parent;
        // The picture.
        double tile;
        boolean large;
        int size;
        float[][] picture;
        /** Its light: the sum over the picture of each pixel's brightness times its area in square degrees. */
        double light;
        /** For a picture not drawn from the photo, the light the photo showed; otherwise negative. */
        double photoLight = -1.0;
        boolean detected;
        /** The light of the catalogue's stars within its outline, as 10^(-0.4 m) summed: drawn as stars already. */
        double starLight;
        String note = "";
        double gain;
        int index;

        String label() {
            StringBuilder b = new StringBuilder();
            if (this.messier > 0) {
                b.append('M').append(this.messier);
            } else if (!this.caldwell.isEmpty()) {
                b.append('C').append(this.caldwell.get(0));
            } else {
                b.append(plainName(this.id));
            }

            String first = this.common.split(",")[0].trim();
            if (!first.isEmpty()) {
                b.append(' ').append(first);
            }

            return b.toString();
        }
    }

    private static List<Thing> readCatalogue(Path sources) throws IOException {
        Map<String, Map<String, String>> rows = new HashMap<>();
        List<String> order = new ArrayList<>();
        for (String file : new String[]{"NGC.csv", "addendum.csv"}) {
            List<String> lines = Files.readAllLines(sources.resolve(file), StandardCharsets.UTF_8);
            String[] columns = lines.get(0).split(";", -1);
            for (int i = 1; i < lines.size(); i++) {
                String[] cells = lines.get(i).split(";", -1);
                Map<String, String> row = new HashMap<>();
                for (int c = 0; c < columns.length && c < cells.length; c++) {
                    row.put(columns[c], cells[c].trim());
                }

                rows.put(row.get("Name"), row);
                order.add(row.get("Name"));
            }
        }

        Map<String, List<Integer>> caldwell = new HashMap<>();
        for (String line : Files.readAllLines(sources.resolve("caldwell.txt"), StandardCharsets.UTF_8)) {
            if (line.startsWith("#") || line.isBlank()) {
                continue;
            }

            String[] parts = line.trim().split("\\s+");
            caldwell.computeIfAbsent(parts[1], k -> new ArrayList<>()).add(Integer.parseInt(parts[0].substring(1)));
        }

        Map<String, Thing> chosen = new HashMap<>();
        List<Thing> things = new ArrayList<>();
        // Duplicates: a Messier or Caldwell number given to an entry that is another object's second name.
        Map<String, List<String>> extraNames = new HashMap<>();
        for (String name : order) {
            Map<String, String> row = rows.get(name);
            String type = row.get("Type");
            if (!type.equals("Dup")) {
                continue;
            }

            String target = !row.get("NGC").isEmpty() ? "NGC" + pad(row.get("NGC")) : (!row.get("IC").isEmpty() ? "IC" + pad(row.get("IC")) : null);
            if (target == null || !rows.containsKey(target)) {
                continue;
            }

            if (!row.get("M").isEmpty()) {
                extraNames.computeIfAbsent(target, k -> new ArrayList<>()).add("M" + Integer.parseInt(row.get("M")));
            }

            for (int c : caldwell.getOrDefault(name, List.of())) {
                extraNames.computeIfAbsent(target, k -> new ArrayList<>()).add("C" + c);
            }

            extraNames.computeIfAbsent(target, k -> new ArrayList<>()).add(plainName(name));
        }

        for (String name : order) {
            Map<String, String> row = rows.get(name);
            String type = row.get("Type");
            if (type.equals("Dup") || type.equals("NonEx") || type.equals("Nova")) {
                continue;
            }

            boolean messier = !row.get("M").isEmpty();
            boolean isCaldwell = caldwell.containsKey(name) || extraNames.getOrDefault(name, List.of()).stream().anyMatch(s -> s.matches("C\\d+"));
            boolean hasExtraMessier = extraNames.getOrDefault(name, List.of()).stream().anyMatch(s -> s.matches("M\\d+"));
            boolean named = !row.get("Common names").isEmpty();
            double mag = magnitudeOf(row);
            double size = number(row.get("MajAx"));
            boolean nebula = type.equals("HII") || type.equals("EmN") || type.equals("Neb") || type.equals("RfN") || type.equals("SNR") || type.equals("Cl+N");
            boolean bright = !Double.isNaN(mag) && mag <= 10.0;
            boolean big = nebula && !Double.isNaN(size) && size >= 20.0;
            boolean single = type.equals("*") || type.equals("**") || type.equals("Other");
            if (!(messier || isCaldwell || hasExtraMessier || named || bright || big) || (single && !messier)) {
                continue;
            }

            Thing t = new Thing();
            t.id = name;
            t.type = type;
            t.kind = kindOf(type);
            t.rightAscension = sexagesimal(row.get("RA")) * 15.0;
            t.declination = sexagesimal(row.get("Dec"));
            t.major = size;
            t.minor = number(row.get("MinAx"));
            t.angle = number(row.get("PosAng"));
            t.magnitude = mag;
            t.common = row.get("Common names");
            t.messier = messier ? Integer.parseInt(row.get("M")) : 0;
            t.caldwell.addAll(caldwell.getOrDefault(name, List.of()));
            if (t.messier > 0) {
                t.aliases.add("M" + t.messier);
            }

            for (int c : t.caldwell) {
                t.aliases.add("C" + c);
            }

            for (String extra : extraNames.getOrDefault(name, List.of())) {
                if (extra.matches("M\\d+") && t.messier == 0) {
                    t.messier = Integer.parseInt(extra.substring(1));
                } else if (extra.matches("C\\d+")) {
                    t.caldwell.add(Integer.parseInt(extra.substring(1)));
                }

                t.aliases.add(extra);
            }

            t.aliases.add(plainName(name));
            for (String other : row.get("Identifiers").split(",")) {
                String o = other.trim();
                if (o.matches("(Mel|Cr|Tr|Sh2?|LBN|Ced|vdB|B) ?-?\\d+.*")) {
                    t.aliases.add(o.replace(" ", ""));
                }
            }

            for (String common : t.common.split(",")) {
                if (!common.isBlank()) {
                    t.aliases.add(common.trim());
                }
            }

            defaultSize(t);
            if (t.kind >= 0) {
                chosen.put(name, t);
                things.add(t);
            }
        }

        things.sort(Comparator.comparingDouble((Thing t) -> -t.major));
        return things;
    }

    private static int kindOf(String type) {
        switch (type) {
            case "G":
                return GALAXY;
            case "GPair":
            case "GTrpl":
            case "GGroup":
                return GROUP;
            case "GCl":
                return GLOBULAR;
            case "OCl":
            case "*Ass":
                return OPEN;
            case "PN":
                return PLANETARY;
            case "SNR":
                return REMNANT;
            case "HII":
            case "EmN":
            case "Neb":
            case "RfN":
            case "Cl+N":
                return NEBULA;
            case "*":
            case "**":
            case "Other":
                return STARS;
            default:
                // Dark nebulae: the Milky Way's map holds them already, as the darkness they are.
                return -1;
        }
    }

    /** Sizes for the objects the catalogue gives none, by kind, in arcminutes; and an outline no thinner than a quarter of its length. */
    private static void defaultSize(Thing t) {
        if (Double.isNaN(t.major) || t.major <= 0.0) {
            double[] sizes = {2.0, 8.0, 12.0, 15.0, 1.0, 30.0, 3.0, 4.0};
            t.major = sizes[Math.max(t.kind, 0)];
        }

        if (Double.isNaN(t.minor) || t.minor <= 0.0) {
            t.minor = t.major;
        }

        t.minor = Math.max(t.minor, t.major * 0.25);
        if (Double.isNaN(t.angle)) {
            t.angle = 0.0;
        }
    }

    private static double magnitudeOf(Map<String, String> row) {
        double v = number(row.get("V-Mag"));
        if (!Double.isNaN(v)) {
            return v;
        }

        double b = number(row.get("B-Mag"));
        if (Double.isNaN(b)) {
            return Double.NaN;
        }

        // Galaxies and globular clusters are yellower than the rest: B - V about 0.8 against 0.4.
        String type = row.get("Type");
        return b - (type.startsWith("G") ? 0.8 : 0.4);
    }

    /**
     * Marks each object that lies within a much bigger one (its middle inside the bigger one's outline, and less than half
     * as long): the bigger one's picture holds it already.
     */
    private static void nest(List<Thing> things) {
        for (int i = 0; i < things.size(); i++) {
            Thing small = things.get(i);
            for (int j = 0; j < i; j++) {
                Thing big = things.get(j);
                if (big.parent != null || big.kind < 0 || small.major > big.major * 0.5) {
                    continue;
                }

                double[] p = tangent(big.rightAscension, big.declination, small.rightAscension, small.declination);
                if (p != null && ellipticalRadius(big, p[0] * 60.0, p[1] * 60.0) <= 1.0) {
                    small.parent = big;
                    break;
                }
            }
        }
    }

    // ---------------------------------------------------------------- the stars

    static final class Star {
        double rightAscension;
        double declination;
        double magnitude;
    }

    private static List<Star> readStars(Path tsv) throws IOException {
        List<Star> stars = new ArrayList<>();
        String[] columns = null;
        try (BufferedReader in = Files.newBufferedReader(tsv, StandardCharsets.ISO_8859_1)) {
            String line;
            while ((line = in.readLine()) != null) {
                if (line.startsWith("#") || line.isBlank()) {
                    continue;
                }

                String[] cells = line.split("\t", -1);
                if (columns == null) {
                    columns = cells;
                    continue;
                }

                List<String> names = Arrays.asList(columns);
                if (cells.length < columns.length || !cells[names.indexOf("HIP")].trim().matches("[0-9]+")) {
                    continue;
                }

                String v = cells[names.indexOf("Vmag")].trim();
                if (v.isEmpty()) {
                    continue;
                }

                Star s = new Star();
                String ra = cells[names.indexOf("RAICRS")].trim();
                String de = cells[names.indexOf("DEICRS")].trim();
                if (!ra.isEmpty() && !de.isEmpty()) {
                    s.rightAscension = Double.parseDouble(ra);
                    s.declination = Double.parseDouble(de);
                } else {
                    s.rightAscension = sexagesimal(cells[names.indexOf("RAhms")].trim().replace(' ', ':')) * 15.0;
                    s.declination = sexagesimal(cells[names.indexOf("DEdms")].trim().replace(' ', ':'));
                }

                s.magnitude = Double.parseDouble(v);
                stars.add(s);
            }
        }

        return stars;
    }

    // ---------------------------------------------------------------- fetching the pictures

    private static void fetchAll(List<Thing> things, Path dir) throws Exception {
        Files.createDirectories(dir);
        for (Thing t : things) {
            t.tile = Math.max(LEAST_TILE, t.major / 60.0 * TILE_MARGIN);
            t.large = t.tile > LARGE_FROM;
            t.size = t.large ? LARGE : SMALL;
        }

        HttpClient client = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(30)).followRedirects(HttpClient.Redirect.NORMAL).build();
        ExecutorService pool = Executors.newFixedThreadPool(4);
        List<Future<?>> work = new ArrayList<>();
        int[] fetched = new int[1];
        for (Thing t : things) {
            Path file = dir.resolve(t.id + ".png");
            if (Files.exists(file)) {
                continue;
            }

            work.add(pool.submit(() -> {
                int pixels = fetchPixels(t);
                String url = "https://alasky.cds.unistra.fr/hips-image-services/hips2fits?hips=" + URLEncoder.encode(SURVEY, StandardCharsets.UTF_8)
                    + "&width=" + pixels + "&height=" + pixels + "&fov=" + String.format(Locale.ROOT, "%.6f", t.tile)
                    + "&projection=TAN&coordsys=icrs&rotation_angle=0&ra=" + String.format(Locale.ROOT, "%.6f", t.rightAscension)
                    + "&dec=" + String.format(Locale.ROOT, "%.6f", t.declination) + "&format=png";
                for (int attempt = 0; ; attempt++) {
                    try {
                        HttpResponse<byte[]> r = client.send(HttpRequest.newBuilder(URI.create(url)).timeout(Duration.ofSeconds(120)).build(), HttpResponse.BodyHandlers.ofByteArray());
                        if (r.statusCode() == 200 && r.body().length > 8 && r.body()[1] == 'P') {
                            Files.write(file, r.body());
                            synchronized (fetched) {
                                fetched[0]++;
                                if (fetched[0] % 25 == 0) {
                                    System.out.println("Fetched " + fetched[0] + " pictures");
                                }
                            }

                            return null;
                        }

                        if (attempt >= 3) {
                            throw new IOException(t.id + ": HTTP " + r.statusCode());
                        }
                    } catch (IOException e) {
                        if (attempt >= 3) {
                            throw e;
                        }
                    }

                    Thread.sleep(2000L << attempt);
                }
            }));
        }

        for (Future<?> f : work) {
            f.get();
        }

        pool.shutdown();
    }

    /** The photo's pixels across a picture: its own resolution, but no fewer than the picture's and no more than 1024. */
    private static int fetchPixels(Thing t) {
        return Math.max(t.size, Math.min(1024, (int)Math.ceil(t.tile / SURVEY_PIXEL)));
    }

    // ---------------------------------------------------------------- making a picture

    private static void process(Thing t, Path dir, List<Star> stars) throws IOException {
        BufferedImage image = ImageIO.read(dir.resolve(t.id + ".png").toFile());
        int w = image.getWidth();
        int h = image.getHeight();
        float[][] c = new float[3][w * h];
        int[] row = new int[w];
        for (int y = 0; y < h; y++) {
            image.getRGB(0, y, w, 1, row, 0, w);
            for (int x = 0; x < w; x++) {
                c[0][y * w + x] = (row[x] >> 16 & 0xFF) / 255.0F;
                c[1][y * w + x] = (row[x] >> 8 & 0xFF) / 255.0F;
                c[2][y * w + x] = (row[x] & 0xFF) / 255.0F;
            }
        }

        double scale = t.tile / w;
        takeOutStars(t, c, w, h, scale, stars);
        if (t.kind != OPEN && t.kind != STARS && t.major >= 6.0) {
            int r = (int)Math.max(1, Math.min(6, Math.round(4.0 * SURVEY_PIXEL / scale)));
            for (int k = 0; k < 3; k++) {
                c[k] = median(c[k], w, h, r);
            }
        }

        int n = t.size;
        float[][] p = new float[3][n * n];
        for (int k = 0; k < 3; k++) {
            p[k] = shrink(c[k], w, h, n);
        }

        double texel = t.tile / n;
        double[] er = new double[n * n];
        for (int y = 0; y < n; y++) {
            for (int x = 0; x < n; x++) {
                // East to the left, north up; in arcminutes from the middle.
                double east = -((x + 0.5) / n - 0.5) * t.tile * 60.0;
                double north = -((y + 0.5) / n - 0.5) * t.tile * 60.0;
                er[y * n + x] = ellipticalRadius(t, east, north);
            }
        }

        double noise = 0.0;
        for (int k = 0; k < 3; k++) {
            noise += subtractPlane(p[k], n, er);
        }

        noise /= 3.0;
        double light = 0.0;
        double peak = 0.0;
        double inside = 0.0;
        int insideCount = 0;
        for (int i = 0; i < n * n; i++) {
            double fade = 1.0 - smooth(EDGE_IN, EDGE_OUT, er[i]);
            for (int k = 0; k < 3; k++) {
                p[k][i] = (float)Math.max(0.0, p[k][i] * fade);
            }

            double lum = 0.2126 * p[0][i] + 0.7152 * p[1][i] + 0.0722 * p[2][i];
            light += lum * texel * texel;
            if (er[i] <= 1.0) {
                peak = Math.max(peak, lum);
                inside += lum;
                insideCount++;
            }
        }

        // A galaxy, globular cluster or planetary nebula the photo does not show (too faint or too small for it) is drawn
        // as a soft spot of its size, in the colour of its kind, its brightness from the catalogue. A star cluster is
        // drawn from the photo whatever: what is left of it there, the stars too faint for the catalogue, is its glow. A
        // small nebula the photo does not show is too faint to see, and is left out; a big one, half a degree or more,
        // stands out from the Milky Way round it less than its pixels scatter, but is there, and is drawn from the photo.
        t.detected = peak > 4.0 * noise + 0.004 && inside / Math.max(1, insideCount) > 0.5 * noise;
        boolean cluster = t.kind == OPEN || t.kind == STARS;
        if (!t.detected && (t.kind == NEBULA || t.kind == REMNANT) && t.major >= 30.0) {
            t.note = "faint in the photo";
        } else if (!t.detected && (t.kind == NEBULA || t.kind == REMNANT)) {
            t.note = "too faint for the photo";
        } else if (cluster && t.major < 90.0) {
            // What the photo keeps of a star cluster's light, with its catalogue stars taken out, is blotchy: the stars
            // just too faint for the catalogue, which it shows as big as the bright ones, and the patches filled in
            // where those were. Spread smoothly over the cluster it is the unresolved glow the eye sees, in the
            // colour the photo gives it, half paled.
            double[] mean = new double[3];
            for (int i = 0; i < n * n; i++) {
                if (er[i] <= 1.0) {
                    for (int k = 0; k < 3; k++) {
                        mean[k] += p[k][i];
                    }
                }
            }

            double most = Math.max(mean[0], Math.max(mean[1], mean[2]));
            float[] tint = new float[3];
            for (int k = 0; k < 3; k++) {
                tint[k] = (float)(most > 0.0 ? 0.5 + 0.5 * mean[k] / most : 1.0);
            }

            double was = light;
            light = 0.0;
            for (int i = 0; i < n * n; i++) {
                double v = Math.exp(-2.0 * er[i] * er[i]) * (1.0 - smooth(EDGE_IN, EDGE_OUT, er[i]));
                for (int k = 0; k < 3; k++) {
                    p[k][i] = (float)(v * tint[k]);
                }

                light += (0.2126 * p[0][i] + 0.7152 * p[1][i] + 0.0722 * p[2][i]) * texel * texel;
            }

            // Its light in the photo still counts, for guessing its magnitude where the catalogue gives none.
            t.photoLight = was;
            t.note = "smoothed";
        } else if (!t.detected && !cluster) {
            float[] tint = tintOf(t.kind);
            light = 0.0;
            for (int i = 0; i < n * n; i++) {
                double v = Math.exp(-2.0 * er[i] * er[i]) * (1.0 - smooth(EDGE_IN, EDGE_OUT, er[i]));
                for (int k = 0; k < 3; k++) {
                    p[k][i] = (float)(v * tint[k]);
                }

                light += (0.2126 * p[0][i] + 0.7152 * p[1][i] + 0.0722 * p[2][i]) * texel * texel;
            }

            t.note = "not in the photo";
        }

        t.picture = t.note.startsWith("too faint") ? null : p;
        t.light = light;
    }

    /** Colours for the objects drawn without a picture: galaxies and globular clusters yellowish, planetary nebulae teal. */
    private static float[] tintOf(int kind) {
        switch (kind) {
            case GALAXY:
            case GROUP:
                return new float[]{1.0F, 0.93F, 0.82F};
            case GLOBULAR:
                return new float[]{1.0F, 0.95F, 0.85F};
            case PLANETARY:
                return new float[]{0.62F, 0.95F, 0.9F};
            case NEBULA:
            case REMNANT:
                return new float[]{1.0F, 0.72F, 0.8F};
            default:
                return new float[]{0.9F, 0.93F, 1.0F};
        }
    }

    /**
     * Takes the catalogue's stars out of the photo: for each, the patch its light covers (out to where its glow sinks
     * into what is round it, further the brighter it is) is filled in smoothly from the edge of the patch.
     */
    private static void takeOutStars(Thing t, float[][] c, int w, int h, double scale, List<Star> stars) {
        boolean[] hole = new boolean[w * h];
        float[] lum = new float[w * h];
        for (int i = 0; i < w * h; i++) {
            lum[i] = 0.2126F * c[0][i] + 0.7152F * c[1][i] + 0.0722F * c[2][i];
        }

        double half = t.tile * 0.5 + 0.5;
        int count = 0;
        for (Star s : stars) {
            if (Math.abs(s.declination - t.declination) > half + 0.5) {
                continue;
            }

            double[] p = tangent(t.rightAscension, t.declination, s.rightAscension, s.declination);
            if (p == null || Math.abs(p[0]) > half || Math.abs(p[1]) > half) {
                continue;
            }

            double px = w * 0.5 - p[0] / scale;
            double py = h * 0.5 - p[1] / scale;
            double typical = haloRadius(s.magnitude) / scale;
            int reach = (int)Math.ceil(Math.max(2.0, Math.min(typical * 1.8, w / 3.0)));
            if (px < -reach || py < -reach || px > w + reach || py > h + reach) {
                continue;
            }

            // Out from the star until its glow has sunk into the light round it: not as far where it lies on a bright
            // nebula, further where a crowd of stars round it keeps the light up.
            double sky = ringMedian(lum, w, h, px, py, reach, reach + 3);
            double top = ringMedian(lum, w, h, px, py, 0, 1.5);
            int r = (int)Math.max(1, Math.floor(typical * 0.5));
            while (r < reach) {
                double ring = ringMedian(lum, w, h, px, py, r, r + 1);
                if (Double.isNaN(ring) || ring - sky < 0.03 || ring - sky < 0.05 * (top - sky)) {
                    break;
                }

                r++;
            }

            double radius = r * 1.2 + 1.0;
            if (ellipticalRadius(t, p[0] * 60.0, p[1] * 60.0) <= 1.0) {
                t.starLight += Math.pow(10.0, -0.4 * s.magnitude);
            }

            for (int y = (int)Math.floor(py - radius); y <= (int)Math.ceil(py + radius); y++) {
                for (int x = (int)Math.floor(px - radius); x <= (int)Math.ceil(px + radius); x++) {
                    if (x >= 0 && y >= 0 && x < w && y < h && Math.hypot(x + 0.5 - px, y + 0.5 - py) <= radius) {
                        hole[y * w + x] = true;
                    }
                }
            }

            count++;
        }

        if (count > 0) {
            for (float[] channel : c) {
                fill(channel, hole, w, h);
            }
        }
    }

    /**
     * How far a star's glow reaches in the photo, in degrees, where it sinks to within 0.03 of the sky round it: measured
     * on the photos, 2.4 minutes of arc at magnitude 7.5 and 1.3 times as far for each magnitude brighter (11 at 1.5).
     */
    private static double haloRadius(double magnitude) {
        return 2.4 / 60.0 * Math.pow(1.3, 7.5 - magnitude);
    }

    /** The middle value of the pixels between two radii round a point, or NaN if none is in the picture. */
    private static double ringMedian(float[] v, int w, int h, double cx, double cy, double inner, double outer) {
        List<Float> ring = new ArrayList<>();
        for (int y = (int)Math.floor(cy - outer); y <= (int)Math.ceil(cy + outer); y++) {
            for (int x = (int)Math.floor(cx - outer); x <= (int)Math.ceil(cx + outer); x++) {
                if (x < 0 || y < 0 || x >= w || y >= h) {
                    continue;
                }

                double d = Math.hypot(x + 0.5 - cx, y + 0.5 - cy);
                if (d >= inner && d < outer) {
                    ring.add(v[y * w + x]);
                }
            }
        }

        if (ring.isEmpty()) {
            return Double.NaN;
        }

        ring.sort(null);
        return ring.get(ring.size() / 2);
    }

    /** Fills the holes smoothly from their edges: first each from the mean of its edge, then made the mean of its neighbours over and over. */
    private static void fill(float[] v, boolean[] hole, int w, int h) {
        int[] cells = new int[w * h];
        int count = 0;
        double edge = 0.0;
        int edges = 0;
        for (int i = 0; i < w * h; i++) {
            if (hole[i]) {
                cells[count++] = i;
            } else {
                int x = i % w;
                int y = i / w;
                if ((x > 0 && hole[i - 1]) || (x < w - 1 && hole[i + 1]) || (y > 0 && hole[i - w]) || (y < h - 1 && hole[i + w])) {
                    edge += v[i];
                    edges++;
                }
            }
        }

        float start = edges > 0 ? (float)(edge / edges) : 0.0F;
        for (int k = 0; k < count; k++) {
            v[cells[k]] = start;
        }

        // Coarse to fine: big holes need long reaches, so the first passes look further.
        for (int step = 16; step >= 1; step /= 2) {
            for (int pass = 0; pass < 60; pass++) {
                for (int k = 0; k < count; k++) {
                    int i = cells[k];
                    int x = i % w;
                    int y = i / w;
                    float up = v[Math.max(0, y - step) * w + x];
                    float down = v[Math.min(h - 1, y + step) * w + x];
                    float left = v[y * w + Math.max(0, x - step)];
                    float right = v[y * w + Math.min(w - 1, x + step)];
                    v[i] = (up + down + left + right) * 0.25F;
                }
            }
        }
    }

    /** The middle value of each square of (2r+1) pixels a side round each pixel. */
    private static float[] median(float[] in, int w, int h, int r) {
        float[] out = new float[in.length];
        float[] window = new float[(2 * r + 1) * (2 * r + 1)];
        for (int y = 0; y < h; y++) {
            for (int x = 0; x < w; x++) {
                int k = 0;
                for (int dy = -r; dy <= r; dy++) {
                    int yy = Math.max(0, Math.min(h - 1, y + dy)) * w;
                    for (int dx = -r; dx <= r; dx++) {
                        window[k++] = in[yy + Math.max(0, Math.min(w - 1, x + dx))];
                    }
                }

                out[y * w + x] = select(window, k / 2);
            }
        }

        return out;
    }

    /** The k-th smallest of the values (quickselect; the array is reordered). */
    private static float select(float[] a, int k) {
        int lo = 0;
        int hi = a.length - 1;
        while (lo < hi) {
            float pivot = a[(lo + hi) >>> 1];
            int i = lo;
            int j = hi;
            while (i <= j) {
                while (a[i] < pivot) {
                    i++;
                }

                while (a[j] > pivot) {
                    j--;
                }

                if (i <= j) {
                    float s = a[i];
                    a[i] = a[j];
                    a[j] = s;
                    i++;
                    j--;
                }
            }

            if (k <= j) {
                hi = j;
            } else if (k >= i) {
                lo = i;
            } else {
                return a[k];
            }
        }

        return a[k];
    }

    /** A square picture made n pixels across, each the mean of the part of the original it covers. */
    private static float[] shrink(float[] in, int w, int h, int n) {
        float[] out = new float[n * n];
        for (int y = 0; y < n; y++) {
            double y0 = (double)y * h / n;
            double y1 = (double)(y + 1) * h / n;
            for (int x = 0; x < n; x++) {
                double x0 = (double)x * w / n;
                double x1 = (double)(x + 1) * w / n;
                double sum = 0.0;
                double area = 0.0;
                for (int sy = (int)Math.floor(y0); sy < Math.ceil(y1); sy++) {
                    double fy = Math.min(y1, sy + 1) - Math.max(y0, sy);
                    for (int sx = (int)Math.floor(x0); sx < Math.ceil(x1); sx++) {
                        double fx = Math.min(x1, sx + 1) - Math.max(x0, sx);
                        sum += in[Math.min(h - 1, sy) * w + Math.min(w - 1, sx)] * fx * fy;
                        area += fx * fy;
                    }
                }

                out[y * n + x] = (float)(sum / area);
            }
        }

        return out;
    }

    /**
     * Takes away the sky round the object: a plane fitted to the pixels outside its outline, twice, leaving out those
     * more than two and a half deviations from it. Gives back how much the sky's pixels still scatter about it.
     */
    private static double subtractPlane(float[] v, int n, double[] er) {
        boolean[] use = new boolean[n * n];
        int used = 0;
        for (int i = 0; i < n * n; i++) {
            use[i] = er[i] >= EDGE_OUT;
            used += use[i] ? 1 : 0;
        }

        if (used < 12) {
            // Hardly any sky in the picture: the darkest tenth of it will do.
            float[] sorted = v.clone();
            Arrays.sort(sorted);
            float floor = sorted[sorted.length / 10];
            for (int i = 0; i < v.length; i++) {
                v[i] -= floor;
            }

            return Math.max(1.0E-3, sorted[sorted.length / 4] - floor);
        }

        double a = 0.0;
        double bx = 0.0;
        double by = 0.0;
        double deviation = 0.0;
        for (int round = 0; round < 3; round++) {
            double[][] m = new double[3][4];
            for (int i = 0; i < n * n; i++) {
                if (!use[i]) {
                    continue;
                }

                double x = (i % n + 0.5) / n - 0.5;
                double y = (i / n + 0.5) / n - 0.5;
                double[] f = {1.0, x, y};
                for (int r = 0; r < 3; r++) {
                    for (int c = 0; c < 3; c++) {
                        m[r][c] += f[r] * f[c];
                    }

                    m[r][3] += f[r] * v[i];
                }
            }

            double[] s = solve(m);
            a = s[0];
            bx = s[1];
            by = s[2];
            double sum = 0.0;
            int count = 0;
            for (int i = 0; i < n * n; i++) {
                if (use[i]) {
                    double d = v[i] - (a + bx * ((i % n + 0.5) / n - 0.5) + by * ((i / n + 0.5) / n - 0.5));
                    sum += d * d;
                    count++;
                }
            }

            deviation = Math.sqrt(sum / Math.max(1, count));
            for (int i = 0; i < n * n; i++) {
                if (use[i]) {
                    double d = v[i] - (a + bx * ((i % n + 0.5) / n - 0.5) + by * ((i / n + 0.5) / n - 0.5));
                    if (Math.abs(d) > 2.5 * deviation) {
                        use[i] = false;
                    }
                }
            }
        }

        for (int i = 0; i < n * n; i++) {
            v[i] -= (float)(a + bx * ((i % n + 0.5) / n - 0.5) + by * ((i / n + 0.5) / n - 0.5));
        }

        return deviation;
    }

    /** Solves three equations by Gaussian elimination; each row is three coefficients and the right-hand side. */
    private static double[] solve(double[][] m) {
        for (int c = 0; c < 3; c++) {
            int best = c;
            for (int r = c + 1; r < 3; r++) {
                if (Math.abs(m[r][c]) > Math.abs(m[best][c])) {
                    best = r;
                }
            }

            double[] s = m[c];
            m[c] = m[best];
            m[best] = s;
            for (int r = 0; r < 3; r++) {
                if (r != c && Math.abs(m[c][c]) > 1.0E-12) {
                    double f = m[r][c] / m[c][c];
                    for (int k = c; k < 4; k++) {
                        m[r][k] -= f * m[c][k];
                    }
                }
            }
        }

        double[] out = new double[3];
        for (int r = 0; r < 3; r++) {
            out[r] = Math.abs(m[r][r]) > 1.0E-12 ? m[r][3] / m[r][r] : 0.0;
        }

        return out;
    }

    // ---------------------------------------------------------------- how bright

    /**
     * Guesses the magnitude of the objects the catalogue gives none (most nebulae) from their light in the photo, by the
     * line that best fits magnitude against the logarithm of the light for the objects whose magnitude is known.
     */
    /** The fit of magnitude to the photo's light, log10 of it, that estimateMagnitudes finds. */
    private static double fitOffset = Double.NaN;
    private static double fitSlope = Double.NaN;

    private static void estimateMagnitudes(List<Thing> things) {
        double sx = 0.0;
        double sy = 0.0;
        double sxx = 0.0;
        double sxy = 0.0;
        int n = 0;
        for (Thing t : things) {
            double l = t.photoLight >= 0.0 ? t.photoLight : t.light;
            if (!Double.isNaN(t.magnitude) && t.detected && l > 0.0) {
                double x = Math.log10(l);
                sx += x;
                sy += t.magnitude;
                sxx += x * x;
                sxy += x * t.magnitude;
                n++;
            }
        }

        double slope = (n * sxy - sx * sy) / (n * sxx - sx * sx);
        double offset = (sy - slope * sx) / n;
        fitOffset = offset;
        fitSlope = slope;
        System.out.printf(Locale.ROOT, "Magnitude from the photo's light: %.2f %+.2f log10(light), from %d objects%n", offset, slope, n);
        for (Thing t : things) {
            if (Double.isNaN(t.magnitude)) {
                double l = t.photoLight >= 0.0 ? t.photoLight : t.light;
                t.magnitude = l > 0.0 ? offset + slope * Math.log10(l) : 11.0;
                t.magnitudeGuessed = true;
            }
        }
    }

    /**
     * How bright the picture is drawn. A star of magnitude m is drawn as one pixel of brightness 10^(-0.2 (m - 2.5))
     * (StarCatalogue.brightnessOf); an object of the same magnitude spread over n sky pixels has that light times the
     * square root of n over them all, times STRENGTH, so it is fainter in each the further it spreads. Its brightest sky
     * pixel is kept at FAINTEST_PEAK at the least.
     */
    private static void brightness(Thing t) {
        double area = Math.PI / 4.0 * (t.major / 60.0) * (t.minor / 60.0);
        double pixels = Math.max(1.0, area / (SKY_PIXEL * SKY_PIXEL));
        // A star cluster's catalogue stars are drawn as stars: its glow is the light of the rest, from a twentieth to a
        // quarter of the whole (the catalogue's magnitude for the whole often counts bright stars outside its outline).
        // A nebula, or a cluster in one, is drawn as the nebula its picture shows once the stars are out: as bright as
        // the photo makes it by the fit of magnitude to the photo's light, though never brighter than the catalogue has
        // the whole. (A reflection nebula's magnitude in the catalogue is mostly the star that lights it.)
        double magnitude = t.magnitude;
        if (t.kind == OPEN || t.kind == STARS) {
            double whole = Math.pow(10.0, -0.4 * t.magnitude);
            magnitude = -2.5 * Math.log10(Math.max(Math.min(whole - t.starLight, whole * 0.25), whole * 0.05));
        } else if ((t.kind == NEBULA || t.kind == REMNANT || t.type.equals("Cl+N")) && t.detected && t.light > 0.0 && !Double.isNaN(fitOffset)) {
            magnitude = Math.max(t.magnitude, fitOffset + fitSlope * Math.log10(t.light));
            if (magnitude > t.magnitude + 0.5) {
                System.out.printf(Locale.ROOT, "  %s (%s): magnitude %.1f, drawn as %.1f from the photo%n", t.label(), t.type, t.magnitude, magnitude);
            }
        }

        double light = STRENGTH * Math.pow(10.0, -0.2 * (magnitude - 2.5)) * Math.sqrt(pixels) * SKY_PIXEL * SKY_PIXEL;
        double most = 0.0;
        for (float[] channel : t.picture) {
            for (float v : channel) {
                most = Math.max(most, v);
            }
        }

        if (most <= 0.0 || t.light <= 0.0) {
            t.gain = 0.0;
            return;
        }

        for (float[] channel : t.picture) {
            for (int i = 0; i < channel.length; i++) {
                channel[i] /= most;
            }
        }

        t.gain = light / t.light * most;
        double peak = skyPeak(t) * t.gain;
        if (peak < FAINTEST_PEAK) {
            t.gain *= FAINTEST_PEAK / peak;
        }
    }

    /** The brightest sky pixel of the (stored) picture at the normal field of view, as a share of the stored values. */
    private static double skyPeak(Thing t) {
        int n = t.size;
        double texel = t.tile / n;
        // A sky pixel is this many of the picture's pixels across; the mean over a square of it round each pixel.
        double span = Math.max(1.0, SKY_PIXEL / texel);
        int r = (int)Math.floor(span / 2.0);
        double best = 0.0;
        for (int y = 0; y < n; y++) {
            for (int x = 0; x < n; x++) {
                double sum = 0.0;
                for (int dy = -r; dy <= r; dy++) {
                    for (int dx = -r; dx <= r; dx++) {
                        int xx = x + dx;
                        int yy = y + dy;
                        if (xx >= 0 && yy >= 0 && xx < n && yy < n) {
                            float[][] p = t.picture;
                            int i = yy * n + xx;
                            sum += 0.2126 * p[0][i] + 0.7152 * p[1][i] + 0.0722 * p[2][i];
                        }
                    }
                }

                // Where the sky pixel is wider than the picture, the light is spread over all of it.
                best = Math.max(best, sum / (span * span));
            }
        }

        return best;
    }

    // ---------------------------------------------------------------- writing

    private static void writeSheets(List<Thing> things, Path out) throws IOException {
        int small = 0;
        int large = 0;
        for (Thing t : things) {
            t.index = t.large ? large++ : small++;
        }

        BufferedImage smallSheet = new BufferedImage(SMALL * SMALL_ROW, SMALL * Math.max(1, (small + SMALL_ROW - 1) / SMALL_ROW), BufferedImage.TYPE_INT_RGB);
        BufferedImage largeSheet = new BufferedImage(LARGE * LARGE_ROW, LARGE * Math.max(1, (large + LARGE_ROW - 1) / LARGE_ROW), BufferedImage.TYPE_INT_RGB);
        for (Thing t : things) {
            BufferedImage sheet = t.large ? largeSheet : smallSheet;
            int perRow = t.large ? LARGE_ROW : SMALL_ROW;
            int n = t.size;
            int ox = t.index % perRow * n;
            int oy = t.index / perRow * n;
            for (int y = 0; y < n; y++) {
                for (int x = 0; x < n; x++) {
                    int i = y * n + x;
                    sheet.setRGB(ox + x, oy + y, srgb(t.picture[0][i]) << 16 | srgb(t.picture[1][i]) << 8 | srgb(t.picture[2][i]));
                }
            }
        }

        ImageIO.write(smallSheet, "png", out.resolve("deep_sky_small.png").toFile());
        ImageIO.write(largeSheet, "png", out.resolve("deep_sky_large.png").toFile());
        System.out.println(small + " small pictures and " + large + " large");
    }

    private static void writeData(List<Thing> things, Path file) throws IOException {
        try (DataOutputStream out = new DataOutputStream(new BufferedOutputStream(Files.newOutputStream(file)))) {
            out.writeInt(1);
            int count = 0;
            for (Thing t : things) {
                count += t.kind >= 0 ? 1 : 0;
            }

            out.writeInt(count);
            for (Thing t : things) {
                if (t.kind < 0) {
                    continue;
                }

                out.writeUTF(t.id);
                out.writeUTF(t.label());
                out.writeUTF(String.join(",", t.aliases));
                out.writeByte(t.kind);
                out.writeFloat((float)t.rightAscension);
                out.writeFloat((float)t.declination);
                out.writeFloat((float)(t.major / 60.0));
                out.writeFloat((float)(t.minor / 60.0));
                out.writeFloat((float)t.angle);
                out.writeFloat((float)(Double.isNaN(t.magnitude) ? 11.0 : t.magnitude));
                boolean drawn = t.parent == null && t.picture != null;
                out.writeByte(drawn ? (t.large ? 1 : 0) : -1);
                out.writeShort(drawn ? t.index : 0);
                out.writeFloat((float)(drawn ? t.tile : 0.0));
                out.writeFloat((float)(drawn ? t.gain : 0.0));
            }
        }
    }

    /**
     * Sheets for checking the pictures by eye, eight objects to a row: for each, the photo as fetched, the picture made
     * from it (brightened to show its shape), and the picture as the game's sky pixels show it, at its real brightness.
     * Also a list of every object with its numbers.
     */
    private static void review(List<Thing> things, Path photos, Path dir) throws IOException {
        Files.createDirectories(dir);
        int cell = 96;
        int perRow = 6;
        int rowsPerSheet = 8;
        List<Thing> sorted = new ArrayList<>(things);
        sorted.sort(Comparator.comparingDouble((Thing t) -> t.magnitude));
        int perSheet = perRow * rowsPerSheet;
        for (int s = 0; s * perSheet < sorted.size(); s++) {
            BufferedImage sheet = new BufferedImage(perRow * (cell * 3 + 8), rowsPerSheet * (cell + 14), BufferedImage.TYPE_INT_RGB);
            Graphics2D g = sheet.createGraphics();
            g.setRenderingHint(RenderingHints.KEY_TEXT_ANTIALIASING, RenderingHints.VALUE_TEXT_ANTIALIAS_ON);
            g.setFont(new Font(Font.SANS_SERIF, Font.PLAIN, 10));
            for (int k = 0; k < perSheet && s * perSheet + k < sorted.size(); k++) {
                Thing t = sorted.get(s * perSheet + k);
                int x0 = k % perRow * (cell * 3 + 8);
                int y0 = k / perRow * (cell + 14);
                BufferedImage photo = ImageIO.read(photos.resolve(t.id + ".png").toFile());
                g.drawImage(photo, x0, y0, cell, cell, null);
                g.drawImage(picture(t, cell, false), x0 + cell, y0, null);
                g.drawImage(picture(t, cell, true), x0 + cell * 2, y0, null);
                g.setColor(Color.WHITE);
                g.drawString(String.format(Locale.ROOT, "%s  %.1f%s %s", t.label(), t.magnitude, t.magnitudeGuessed ? "?" : "", t.note), x0 + 2, y0 + cell + 11);
            }

            g.dispose();
            ImageIO.write(sheet, "png", dir.resolve(String.format(Locale.ROOT, "sheet_%02d.png", s)).toFile());
        }

        try (PrintWriter list = new PrintWriter(Files.newBufferedWriter(dir.resolve("objects.tsv"), StandardCharsets.UTF_8))) {
            list.println("name\tlabel\ttype\tmagnitude\tguessed\tlength'\twidth'\ttile deg\tgain\tphoto\taliases");
            for (Thing t : sorted) {
                list.printf(Locale.ROOT, "%s\t%s\t%s\t%.2f\t%s\t%.1f\t%.1f\t%.2f\t%.4f\t%s\t%s%n", t.id, t.label(), t.type, t.magnitude, t.magnitudeGuessed, t.major, t.minor, t.tile, t.gain, t.detected, String.join(",", t.aliases));
            }
        }
    }

    /** The picture drawn into a square: brightened to show its shape, or as the game's sky pixels show it at its brightness. */
    private static BufferedImage picture(Thing t, int cell, boolean sky) {
        BufferedImage out = new BufferedImage(cell, cell, BufferedImage.TYPE_INT_RGB);
        int n = t.size;
        double pixels = sky ? Math.max(1.0, t.tile / SKY_PIXEL) : n;
        for (int y = 0; y < cell; y++) {
            for (int x = 0; x < cell; x++) {
                int rgb = 0;
                for (int k = 0; k < 3; k++) {
                    double v;
                    if (sky) {
                        // The sky pixel this point of the square is in, as the mean of the picture over it.
                        int px = (int)Math.floor((x + 0.5) / cell * pixels);
                        int py = (int)Math.floor((y + 0.5) / cell * pixels);
                        double sum = 0.0;
                        int count = 0;
                        for (int sy = (int)Math.floor(py * n / pixels); sy < Math.min(n, Math.ceil((py + 1) * n / pixels)); sy++) {
                            for (int sx = (int)Math.floor(px * n / pixels); sx < Math.min(n, Math.ceil((px + 1) * n / pixels)); sx++) {
                                sum += t.picture[k][sy * n + sx];
                                count++;
                            }
                        }

                        v = sum / Math.max(1, count) * t.gain * Math.min(1.0, t.tile / SKY_PIXEL);
                    } else {
                        v = Math.sqrt(t.picture[k][Math.min(n - 1, y * n / cell) * n + Math.min(n - 1, x * n / cell)]);
                    }

                    rgb = rgb << 8 | (int)Math.round(Math.max(0.0, Math.min(1.0, v)) * 255.0);
                }

                out.setRGB(x, y, rgb);
            }
        }

        return out;
    }

    // ---------------------------------------------------------------- helpers

    /**
     * Where a point of the sky falls on the plane touching the sky at a middle point (the gnomonic projection, as the
     * photos are cut): degrees east and north of the middle; or null for a point on the far side.
     */
    static double[] tangent(double ra0, double dec0, double ra, double dec) {
        double a0 = Math.toRadians(ra0);
        double d0 = Math.toRadians(dec0);
        double a = Math.toRadians(ra);
        double d = Math.toRadians(dec);
        double cos = Math.sin(d0) * Math.sin(d) + Math.cos(d0) * Math.cos(d) * Math.cos(a - a0);
        if (cos <= 0.0) {
            return null;
        }

        double east = Math.cos(d) * Math.sin(a - a0) / cos;
        double north = (Math.cos(d0) * Math.sin(d) - Math.sin(d0) * Math.cos(d) * Math.cos(a - a0)) / cos;
        return new double[]{Math.toDegrees(east), Math.toDegrees(north)};
    }

    /** How far a point (arcminutes east and north of an object's middle) is out on the object's outline: 1 on its edge. */
    static double ellipticalRadius(Thing t, double east, double north) {
        double pa = Math.toRadians(t.angle);
        double along = east * Math.sin(pa) + north * Math.cos(pa);
        double across = east * Math.cos(pa) - north * Math.sin(pa);
        double a = Math.max(t.major * 0.5, 1.0E-3);
        double b = Math.max(t.minor * 0.5, 1.0E-3);
        return Math.sqrt(along * along / (a * a) + across * across / (b * b));
    }

    private static double sexagesimal(String text) {
        String t = text.trim();
        boolean negative = t.startsWith("-");
        String[] parts = t.replace("+", "").replace("-", "").split(":");
        double value = Double.parseDouble(parts[0]) + Double.parseDouble(parts[1]) / 60.0 + (parts.length > 2 ? Double.parseDouble(parts[2]) / 3600.0 : 0.0);
        return negative ? -value : value;
    }

    private static double number(String s) {
        return s == null || s.isEmpty() ? Double.NaN : Double.parseDouble(s);
    }

    private static String pad(String number) {
        String n = number.trim();
        while (n.length() < 4) {
            n = "0" + n;
        }

        return n;
    }

    /** NGC0224 as NGC224. */
    private static String plainName(String id) {
        return id.replaceFirst("^(NGC|IC)0+", "$1");
    }

    private static double smooth(double edge0, double edge1, double x) {
        double t = Math.max(0.0, Math.min(1.0, (x - edge0) / (edge1 - edge0)));
        return t * t * (3.0 - 2.0 * t);
    }

    private static int srgb(float v) {
        double c = Math.max(0.0, Math.min(1.0, v));
        double e = c <= 0.0031308 ? c * 12.92 : 1.055 * Math.pow(c, 1.0 / 2.4) - 0.055;
        return (int)Math.round(e * 255.0);
    }
}
