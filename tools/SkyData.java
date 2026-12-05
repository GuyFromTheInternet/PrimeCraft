import java.awt.image.BufferedImage;
import java.io.BufferedOutputStream;
import java.io.BufferedReader;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Comparator;
import java.util.List;
import java.util.Locale;
import javax.imageio.ImageIO;

/**
 * Makes the night sky's data from public sources: the stars from the Hipparcos Catalogue, and the glow of the Milky
 * Way, with its dust lanes, star clouds and nebulae, from ESO's photograph of the whole sky.
 *
 * <pre>
 * java tools/SkyData.java &lt;hip_main.tsv&gt; &lt;eso0932a.jpg&gt; &lt;output dir&gt;
 * </pre>
 *
 * <p>Run tools/DeepSky.java first: the galaxies, clusters and nebulae it draws on their own (from
 * &lt;output dir&gt;/sky/deep_sky.dat) are taken out of the Milky Way's map, so that they are not drawn twice.
 *
 * <ul>
 * <li>hip_main.tsv is the Hipparcos Main Catalogue (ESA 1997, CDS catalogue I/239) to magnitude 8, as tab-separated
 * values with the columns HIP, RAhms, DEdms, RAICRS, DEICRS, Vmag and B-V. VizieR gives it at
 * {@code https://vizier.cds.unistra.fr/viz-bin/asu-tsv?-source=I/239/hip_main&-out=HIP,RAhms,DEdms,RAICRS,DEICRS,Vmag,B-V&Vmag=%3C%3D8.0&-out.max=unlimited},
 * and its mirrors at the same path.</li>
 * <li>eso0932a.jpg is "The Milky Way panorama" by ESO/S. Brunier (CC BY 4.0), the large JPEG of
 * {@code https://www.eso.org/public/images/eso0932a/}: the whole sky in galactic coordinates, 6000 by 3000 pixels,
 * centred on the middle of the galaxy with galactic longitude growing to the left.</li>
 * </ul>
 *
 * It writes two files into &lt;output dir&gt;/sky:
 * <ul>
 * <li>stars.dat: every star, brightest first. A big-endian int, the number of stars, then twelve bytes a star: right
 * ascension and declination in degrees (ICRS) as floats, the magnitude V times 100 as a short, and the colour index
 * B-V times 1000 as a short, or -32768 where the catalogue has none.</li>
 * <li>milky_way.png: the light of the Milky Way the photo shows besides the stars, out to 60 degrees of galactic
 * latitude either side of the galaxy's plane, a quarter of a degree a pixel. The top row is latitude 60 north and the
 * middle column longitude 0, growing to the left. Each pixel is how much the photo is brighter there than the empty sky
 * between the stars, on the same scale as the photo's own pixels, stored with the sRGB curve so that the faint parts
 * keep their shades.</li>
 * </ul>
 *
 * <p>The photo is a mosaic of twelve hundred pictures, and its frame is turned by almost four degrees from true
 * galactic coordinates. So its stars are found and matched with the catalogue's, the turn that fits them best is
 * worked out, and the map is read from the photo through it. The stars are then taken out of the light: the faint ones
 * by keeping, of each patch of the photo, a value darker than most of its pixels, and the bright ones, whose halos are
 * too big for that, by filling in where each one is from the light round it. Jupiter, which was in Sagittarius when
 * the photo was taken, goes the same way, and so do the deep sky's objects big enough for the map to hold them.
 */
public final class SkyData {
    private static final double CELL = 0.25;
    private static final double MAP_LATITUDE = 60.0;
    private static final int MAP_WIDTH = (int)Math.round(360.0 / CELL);
    private static final int MAP_HEIGHT = (int)Math.round(2.0 * MAP_LATITUDE / CELL);
    /** Things in the photo that are no stars: right ascension and declination in degrees, and their magnitude. */
    private static final double[][] STRAYS = {{292.58, -21.86, -2.7}};
    /** From equatorial coordinates (ICRS) to galactic ones: The Hipparcos and Tycho Catalogues, volume 1, section 1.5.3. */
    private static final double[][] TO_GALACTIC = {
        {-0.0548755604, -0.8734370902, -0.4838350155},
        {0.4941094279, -0.4448296300, 0.7469822445},
        {-0.8676661490, -0.1980763734, 0.4559837762}
    };

    public static void main(String[] args) throws IOException {
        if (args.length != 3) {
            System.err.println("usage: java tools/SkyData.java <hip_main.tsv> <eso0932a.jpg> <output dir>");
            System.exit(2);
        }

        List<Star> stars = readCatalogue(Paths.get(args[0]));
        Path out = Paths.get(args[2]).resolve("sky");
        Files.createDirectories(out);
        writeStars(stars, out.resolve("stars.dat"));
        System.out.println(stars.size() + " stars, to magnitude " + stars.get(stars.size() - 1).magnitude);

        BufferedImage image = ImageIO.read(Paths.get(args[1]).toFile());
        if (image == null || image.getWidth() != 2 * image.getHeight()) {
            fail(args[1] + " is not a whole-sky picture twice as wide as it is high");
        }

        Photo photo = new Photo(image);
        image = null;
        double[][] turn = align(photo, stars);
        float[][] map = readGlow(photo, turn);
        photo = null;
        takeOutBrightStars(map, stars, readDeepSky(out.resolve("deep_sky.dat")));
        subtractSky(map);
        writeMap(map, out.resolve("milky_way.png"));
        System.out.println("Wrote " + out.resolve("stars.dat") + " and " + out.resolve("milky_way.png"));
    }

    // ---------------------------------------------------------------- the catalogue

    private static final class Star {
        final double rightAscension;
        final double declination;
        final float magnitude;
        final float colorIndex;
        /** Its direction in galactic coordinates: towards the middle of the galaxy, towards longitude 90, north. */
        final double[] galactic;

        Star(double rightAscension, double declination, float magnitude, float colorIndex) {
            this.rightAscension = rightAscension;
            this.declination = declination;
            this.magnitude = magnitude;
            this.colorIndex = colorIndex;
            this.galactic = galacticOf(rightAscension, declination);
        }
    }

    private static List<Star> readCatalogue(Path tsv) throws IOException {
        List<Star> stars = new ArrayList<>();
        String[] columns = null;
        int hip = -1;
        int raHms = -1;
        int deDms = -1;
        int ra = -1;
        int de = -1;
        int v = -1;
        int bv = -1;

        try (BufferedReader in = Files.newBufferedReader(tsv, StandardCharsets.ISO_8859_1)) {
            String line;
            while ((line = in.readLine()) != null) {
                if (line.startsWith("#") || line.trim().isEmpty()) {
                    continue;
                }

                String[] cells = line.split("\t", -1);
                if (columns == null) {
                    columns = cells;
                    List<String> names = Arrays.asList(columns);
                    hip = names.indexOf("HIP");
                    raHms = names.indexOf("RAhms");
                    deDms = names.indexOf("DEdms");
                    ra = names.indexOf("RAICRS");
                    de = names.indexOf("DEICRS");
                    v = names.indexOf("Vmag");
                    bv = names.indexOf("B-V");
                    if (hip < 0 || raHms < 0 || deDms < 0 || ra < 0 || de < 0 || v < 0 || bv < 0) {
                        fail(tsv + " needs the columns HIP, RAhms, DEdms, RAICRS, DEICRS, Vmag and B-V; it has " + names);
                    }

                    continue;
                }

                // The units and the dashes under the column names.
                if (cells.length < columns.length || !cells[hip].trim().matches("[0-9]+")) {
                    continue;
                }

                String magnitude = cells[v].trim();
                if (magnitude.isEmpty()) {
                    continue;
                }

                // A few stars have no position of their own from the satellite; for those the catalogue's sexagesimal
                // one, from before the mission, is near enough.
                double alpha;
                double delta;
                if (!cells[ra].trim().isEmpty() && !cells[de].trim().isEmpty()) {
                    alpha = Double.parseDouble(cells[ra].trim());
                    delta = Double.parseDouble(cells[de].trim());
                } else {
                    alpha = sexagesimal(cells[raHms]) * 15.0;
                    delta = sexagesimal(cells[deDms]);
                }

                String color = cells[bv].trim();
                stars.add(new Star(alpha, delta, Float.parseFloat(magnitude), color.isEmpty() ? Float.NaN : Float.parseFloat(color)));
            }
        }

        if (stars.size() < 1000) {
            fail(tsv + " holds only " + stars.size() + " stars");
        }

        stars.sort(Comparator.comparingDouble(s -> s.magnitude));
        return stars;
    }

    /** "dd mm ss.s", with a sign or without, as a number. */
    private static double sexagesimal(String text) {
        String t = text.trim();
        boolean negative = t.startsWith("-");
        String[] parts = t.replace("+", "").replace("-", "").trim().split("\\s+");
        double value = Double.parseDouble(parts[0]) + Double.parseDouble(parts[1]) / 60.0 + Double.parseDouble(parts[2]) / 3600.0;
        return negative ? -value : value;
    }

    private static void writeStars(List<Star> stars, Path file) throws IOException {
        try (DataOutputStream out = new DataOutputStream(new BufferedOutputStream(Files.newOutputStream(file)))) {
            out.writeInt(stars.size());
            for (Star s : stars) {
                out.writeFloat((float)s.rightAscension);
                out.writeFloat((float)s.declination);
                out.writeShort(Math.round(s.magnitude * 100.0F));
                out.writeShort(Float.isNaN(s.colorIndex) ? Short.MIN_VALUE : Math.round(s.colorIndex * 1000.0F));
            }
        }
    }

    private static double[] galacticOf(double rightAscension, double declination) {
        double a = Math.toRadians(rightAscension);
        double d = Math.toRadians(declination);
        double[] e = {Math.cos(d) * Math.cos(a), Math.cos(d) * Math.sin(a), Math.sin(d)};
        return multiply(TO_GALACTIC, e);
    }

    // ---------------------------------------------------------------- the photo

    private static final class Photo {
        final int width;
        final int height;
        /** Red, green and blue, 0 to 1 as the photo shows them, row by row from the top. */
        final float[][] channels;
        final float[] luminance;

        Photo(BufferedImage image) {
            this.width = image.getWidth();
            this.height = image.getHeight();
            this.channels = new float[3][this.width * this.height];
            this.luminance = new float[this.width * this.height];
            int[] row = new int[this.width];

            for (int y = 0; y < this.height; y++) {
                image.getRGB(0, y, this.width, 1, row, 0, this.width);
                for (int x = 0; x < this.width; x++) {
                    int i = y * this.width + x;
                    float r = (row[x] >> 16 & 0xFF) / 255.0F;
                    float g = (row[x] >> 8 & 0xFF) / 255.0F;
                    float b = (row[x] & 0xFF) / 255.0F;
                    this.channels[0][i] = r;
                    this.channels[1][i] = g;
                    this.channels[2][i] = b;
                    this.luminance[i] = 0.2126F * r + 0.7152F * g + 0.0722F * b;
                }
            }
        }

        /** The direction of a point of the picture, in its own galactic frame. */
        double[] direction(double x, double y) {
            double l = Math.toRadians(180.0 - x / this.width * 360.0);
            double b = Math.toRadians(90.0 - y / this.height * 180.0);
            return new double[]{Math.cos(b) * Math.cos(l), Math.cos(b) * Math.sin(l), Math.sin(b)};
        }
    }

    // ---------------------------------------------------------------- lining the photo up with the sky

    /**
     * Finds how the photo's frame is turned from true galactic coordinates: a rotation that takes a true direction to
     * where the photo shows it. Its stars are matched with the catalogue's, first only the brightest few with room for
     * a big error, then ever more of them more closely, fitting the rotation again each time.
     */
    private static double[][] align(Photo photo, List<Star> stars) {
        Detections found = detectStars(photo, 12000);
        double[][] turn = {{1, 0, 0}, {0, 1, 0}, {0, 0, 1}};
        double[][] stages = {{2.0, 200, 6.0}, {3.0, 600, 3.0}, {4.0, 2000, 1.2}, {5.0, 5000, 0.5}, {6.0, 12000, 0.3}, {6.0, 12000, 0.25}};
        double residual = 0.0;
        int matched = 0;

        for (double[] stage : stages) {
            double faintest = stage[0];
            int candidates = Math.min((int)stage[1], found.count);
            double reach = Math.cos(Math.toRadians(stage[2]));
            boolean[] taken = new boolean[candidates];
            List<double[]> from = new ArrayList<>();
            List<double[]> to = new ArrayList<>();

            for (Star s : stars) {
                if (s.magnitude >= faintest) {
                    break;
                }

                if (Math.abs(s.galactic[2]) > Math.sin(Math.toRadians(68.0))) {
                    continue;
                }

                double[] seen = multiply(turn, s.galactic);
                int best = -1;
                double bestDot = reach;
                for (int j = 0; j < candidates; j++) {
                    double[] d = found.directions[j];
                    double dot = d[0] * seen[0] + d[1] * seen[1] + d[2] * seen[2];
                    if (dot > bestDot && !taken[j]) {
                        bestDot = dot;
                        best = j;
                    }
                }

                if (best >= 0) {
                    taken[best] = true;
                    from.add(s.galactic);
                    to.add(found.directions[best]);
                }
            }

            if (from.size() < 10) {
                fail("could not match the photo's stars with the catalogue's (" + from.size() + " matched)");
            }

            turn = fitRotation(from, to);
            double[] errors = new double[from.size()];
            for (int k = 0; k < errors.length; k++) {
                double[] a = multiply(turn, from.get(k));
                double[] b = to.get(k);
                errors[k] = Math.toDegrees(Math.acos(Math.min(1.0, a[0] * b[0] + a[1] * b[1] + a[2] * b[2])));
            }

            Arrays.sort(errors);
            residual = errors[errors.length / 2];
            matched = errors.length;
        }

        double angle = Math.toDegrees(Math.acos(Math.max(-1.0, Math.min(1.0, (turn[0][0] + turn[1][1] + turn[2][2] - 1.0) / 2.0))));
        System.out.printf(Locale.ROOT, "The photo is turned %.2f degrees from true galactic coordinates; %d stars matched, half of them within %.3f degrees%n", angle, matched, residual);
        if (residual > 0.2) {
            fail("the photo's stars do not line up with the catalogue's well enough");
        }

        return turn;
    }

    private static final class Detections {
        double[][] directions;
        int count;
    }

    /**
     * The photo's stars, the strongest first: points standing out from what is round them, found as the peaks of the
     * photo less its opening (which takes away everything smaller than eleven pixels), away from the poles where the
     * picture is stretched.
     */
    private static Detections detectStars(Photo photo, int most) {
        int w = photo.width;
        int h = photo.height;
        int top = h * 22 / 180;
        int bottom = h * 158 / 180;
        int rows = bottom - top;
        float[] part = Arrays.copyOfRange(photo.luminance, top * w, bottom * w);
        float[] opened = extreme(extreme(part, w, rows, 5, false), w, rows, 5, true);
        float[] peaks = new float[part.length];
        for (int i = 0; i < part.length; i++) {
            peaks[i] = part[i] - opened[i];
        }

        float[] around = extreme(peaks, w, rows, 3, true);
        List<double[]> found = new ArrayList<>();

        for (int y = 4; y < rows - 4; y++) {
            for (int x = 0; x < w; x++) {
                int i = y * w + x;
                float p = peaks[i];
                if (p <= 0.06F || p < around[i]) {
                    continue;
                }

                double flux = 0.0;
                double sx = 0.0;
                double sy = 0.0;
                double weight = 0.0;
                for (int dy = -4; dy <= 4; dy++) {
                    for (int dx = -4; dx <= 4; dx++) {
                        float q = peaks[(y + dy) * w + Math.floorMod(x + dx, w)];
                        flux += q;
                        if (Math.abs(dx) <= 2 && Math.abs(dy) <= 2 && q > 0.0F) {
                            sx += q * dx;
                            sy += q * dy;
                            weight += q;
                        }
                    }
                }

                found.add(new double[]{x + 0.5 + sx / weight, top + y + 0.5 + sy / weight, flux});
            }
        }

        found.sort((a, b) -> Double.compare(b[2], a[2]));
        Detections d = new Detections();
        d.count = Math.min(most, found.size());
        d.directions = new double[d.count][];
        for (int j = 0; j < d.count; j++) {
            d.directions[j] = photo.direction(found.get(j)[0], found.get(j)[1]);
        }

        return d;
    }

    /** The least or greatest value within a square of a radius round each pixel; rows wrap round, columns stop at the edges. */
    private static float[] extreme(float[] in, int w, int h, int radius, boolean greatest) {
        float[] across = new float[in.length];
        for (int y = 0; y < h; y++) {
            for (int x = 0; x < w; x++) {
                float e = in[y * w + x];
                for (int d = -radius; d <= radius; d++) {
                    float q = in[y * w + Math.floorMod(x + d, w)];
                    e = greatest ? Math.max(e, q) : Math.min(e, q);
                }

                across[y * w + x] = e;
            }
        }

        float[] out = new float[in.length];
        for (int y = 0; y < h; y++) {
            for (int x = 0; x < w; x++) {
                float e = across[y * w + x];
                for (int d = -radius; d <= radius; d++) {
                    float q = across[Math.max(0, Math.min(h - 1, y + d)) * w + x];
                    e = greatest ? Math.max(e, q) : Math.min(e, q);
                }

                out[y * w + x] = e;
            }
        }

        return out;
    }

    /**
     * The rotation that best takes each direction of one list onto the same one of the other (least squares), by Horn's
     * method: it is the unit quaternion that is the eigenvector of a 4 by 4 matrix with the greatest eigenvalue.
     */
    private static double[][] fitRotation(List<double[]> from, List<double[]> to) {
        double[][] s = new double[3][3];
        for (int k = 0; k < from.size(); k++) {
            for (int i = 0; i < 3; i++) {
                for (int j = 0; j < 3; j++) {
                    s[i][j] += from.get(k)[i] * to.get(k)[j];
                }
            }
        }

        double[][] n = {
            {s[0][0] + s[1][1] + s[2][2], s[1][2] - s[2][1], s[2][0] - s[0][2], s[0][1] - s[1][0]},
            {s[1][2] - s[2][1], s[0][0] - s[1][1] - s[2][2], s[0][1] + s[1][0], s[2][0] + s[0][2]},
            {s[2][0] - s[0][2], s[0][1] + s[1][0], -s[0][0] + s[1][1] - s[2][2], s[1][2] + s[2][1]},
            {s[0][1] - s[1][0], s[2][0] + s[0][2], s[1][2] + s[2][1], -s[0][0] - s[1][1] + s[2][2]}
        };
        double[][] vectors = {{1, 0, 0, 0}, {0, 1, 0, 0}, {0, 0, 1, 0}, {0, 0, 0, 1}};
        jacobi(n, vectors);
        int best = 0;
        for (int i = 1; i < 4; i++) {
            if (n[i][i] > n[best][best]) {
                best = i;
            }
        }

        double q0 = vectors[0][best];
        double qx = vectors[1][best];
        double qy = vectors[2][best];
        double qz = vectors[3][best];
        return new double[][]{
            {q0 * q0 + qx * qx - qy * qy - qz * qz, 2 * (qx * qy - q0 * qz), 2 * (qx * qz + q0 * qy)},
            {2 * (qy * qx + q0 * qz), q0 * q0 - qx * qx + qy * qy - qz * qz, 2 * (qy * qz - q0 * qx)},
            {2 * (qz * qx - q0 * qy), 2 * (qz * qy + q0 * qx), q0 * q0 - qx * qx - qy * qy + qz * qz}
        };
    }

    /** Diagonalises a symmetric matrix in place by Jacobi rotations, gathering the eigenvectors as the columns of vectors. */
    private static void jacobi(double[][] a, double[][] vectors) {
        int n = a.length;
        for (int sweep = 0; sweep < 100; sweep++) {
            double off = 0.0;
            for (int p = 0; p < n; p++) {
                for (int q = p + 1; q < n; q++) {
                    off += a[p][q] * a[p][q];
                }
            }

            if (off < 1.0E-24) {
                return;
            }

            for (int p = 0; p < n; p++) {
                for (int q = p + 1; q < n; q++) {
                    if (Math.abs(a[p][q]) < 1.0E-30) {
                        continue;
                    }

                    double theta = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
                    double t = Math.signum(theta) / (Math.abs(theta) + Math.sqrt(theta * theta + 1.0));
                    if (theta == 0.0) {
                        t = 1.0;
                    }

                    double c = 1.0 / Math.sqrt(t * t + 1.0);
                    double s = t * c;
                    for (int k = 0; k < n; k++) {
                        double akp = a[k][p];
                        double akq = a[k][q];
                        a[k][p] = c * akp - s * akq;
                        a[k][q] = s * akp + c * akq;
                    }

                    for (int k = 0; k < n; k++) {
                        double apk = a[p][k];
                        double aqk = a[q][k];
                        a[p][k] = c * apk - s * aqk;
                        a[q][k] = s * apk + c * aqk;
                    }

                    for (int k = 0; k < n; k++) {
                        double vkp = vectors[k][p];
                        double vkq = vectors[k][q];
                        vectors[k][p] = c * vkp - s * vkq;
                        vectors[k][q] = s * vkp + c * vkq;
                    }
                }
            }
        }
    }

    // ---------------------------------------------------------------- the glow

    /**
     * The map, read from the photo through the turn: for each cell, of the photo's five by five pixels round where it
     * shows that cell, a value darker than seven in ten of them, colour by colour, which passes over the faint stars;
     * then the middle value of each three by three cells, which smooths what is left of them.
     */
    private static float[][] readGlow(Photo photo, double[][] turn) {
        float[][] map = new float[3][MAP_WIDTH * MAP_HEIGHT];
        float[] patch = new float[25];

        for (int y = 0; y < MAP_HEIGHT; y++) {
            double b = Math.toRadians(MAP_LATITUDE - (y + 0.5) * CELL);
            for (int x = 0; x < MAP_WIDTH; x++) {
                double l = Math.toRadians(180.0 - (x + 0.5) * CELL);
                double[] seen = multiply(turn, new double[]{Math.cos(b) * Math.cos(l), Math.cos(b) * Math.sin(l), Math.sin(b)});
                double pl = Math.toDegrees(Math.atan2(seen[1], seen[0]));
                double pb = Math.toDegrees(Math.asin(Math.max(-1.0, Math.min(1.0, seen[2]))));
                int px = (int)Math.floor((180.0 - pl) / 360.0 * photo.width);
                int py = (int)Math.floor((90.0 - pb) / 180.0 * photo.height);

                for (int c = 0; c < 3; c++) {
                    int k = 0;
                    for (int dy = -2; dy <= 2; dy++) {
                        int row = Math.max(0, Math.min(photo.height - 1, py + dy)) * photo.width;
                        for (int dx = -2; dx <= 2; dx++) {
                            patch[k++] = photo.channels[c][row + Math.floorMod(px + dx, photo.width)];
                        }
                    }

                    Arrays.sort(patch);
                    map[c][y * MAP_WIDTH + x] = patch[7];
                }
            }
        }

        float[] nine = new float[9];
        for (int c = 0; c < 3; c++) {
            float[] in = map[c];
            float[] out = new float[in.length];
            for (int y = 0; y < MAP_HEIGHT; y++) {
                for (int x = 0; x < MAP_WIDTH; x++) {
                    int k = 0;
                    for (int dy = -1; dy <= 1; dy++) {
                        int row = Math.max(0, Math.min(MAP_HEIGHT - 1, y + dy)) * MAP_WIDTH;
                        for (int dx = -1; dx <= 1; dx++) {
                            nine[k++] = in[row + Math.floorMod(x + dx, MAP_WIDTH)];
                        }
                    }

                    Arrays.sort(nine);
                    out[y * MAP_WIDTH + x] = nine[4];
                }
            }

            map[c] = out;
        }

        return map;
    }

    /**
     * The deep sky's objects drawn on their own, a quarter of a degree long or more (smaller ones the map hardly holds):
     * for each, its direction in galactic coordinates, its length and width in degrees and the angle of its length from
     * north through east, and its right ascension and declination. None if there is no deep_sky.dat.
     */
    private static List<double[]> readDeepSky(Path file) throws IOException {
        List<double[]> things = new ArrayList<>();
        if (!Files.exists(file)) {
            System.out.println("No " + file + ": the map keeps the deep sky's objects (run tools/DeepSky.java first)");
            return things;
        }

        try (DataInputStream in = new DataInputStream(Files.newInputStream(file))) {
            if (in.readInt() != 1) {
                fail(file + " is not version 1");
            }

            int count = in.readInt();
            for (int i = 0; i < count; i++) {
                in.readUTF();
                in.readUTF();
                in.readUTF();
                in.readByte();
                float ra = in.readFloat();
                float dec = in.readFloat();
                float major = in.readFloat();
                float minor = in.readFloat();
                float angle = in.readFloat();
                in.readFloat();
                byte sheet = in.readByte();
                in.readShort();
                in.readFloat();
                in.readFloat();
                if (sheet >= 0 && major >= 0.25F) {
                    double[] g = galacticOf(ra, dec);
                    things.add(new double[]{g[0], g[1], g[2], major, minor, angle, ra, dec});
                }
            }
        }

        return things;
    }

    /**
     * Takes the bright stars' halos out of the map, and Jupiter's, and the deep sky's objects drawn on their own: every
     * cell within reach of one is filled in smoothly from the cells round it (each made the mean of its four neighbours,
     * over and over, first those far off and then ever nearer, so that big patches fill as smoothly as small ones). How
     * far a halo reaches was measured on the photo: 0.12 degrees at magnitude 3, 0.16 degrees more for each magnitude
     * brighter. An object goes out to 1.3 times its outline, where its picture has faded out (tools/DeepSky.java).
     */
    private static void takeOutBrightStars(float[][] map, List<Star> stars, List<double[]> deepSky) {
        boolean[] hidden = new boolean[MAP_WIDTH * MAP_HEIGHT];
        for (double[] thing : deepSky) {
            hideOutline(hidden, thing);
        }

        List<double[]> bright = new ArrayList<>();
        for (Star s : stars) {
            if (s.magnitude < 2.5F) {
                bright.add(new double[]{s.galactic[0], s.galactic[1], s.galactic[2], s.magnitude});
            }
        }

        for (double[] stray : STRAYS) {
            double[] g = galacticOf(stray[0], stray[1]);
            bright.add(new double[]{g[0], g[1], g[2], stray[2]});
        }

        for (double[] s : bright) {
            double radius = 0.12 + 0.16 * (3.0 - s[3]) + 0.15;
            double l = Math.toDegrees(Math.atan2(s[1], s[0]));
            double b = Math.toDegrees(Math.asin(s[2]));
            if (Math.abs(b) > MAP_LATITUDE + radius) {
                continue;
            }

            double cos = Math.cos(Math.toRadians(radius));
            int cells = (int)Math.ceil(radius / CELL / Math.max(0.2, Math.cos(Math.toRadians(b)))) + 1;
            int cx = (int)Math.floor((180.0 - l) / CELL);
            int cy = (int)Math.floor((MAP_LATITUDE - b) / CELL);
            for (int y = cy - cells; y <= cy + cells; y++) {
                if (y < 0 || y >= MAP_HEIGHT) {
                    continue;
                }

                double cb = Math.toRadians(MAP_LATITUDE - (y + 0.5) * CELL);
                for (int x = cx - cells; x <= cx + cells; x++) {
                    double cl = Math.toRadians(180.0 - (Math.floorMod(x, MAP_WIDTH) + 0.5) * CELL);
                    double dot = Math.cos(cb) * Math.cos(cl) * s[0] + Math.cos(cb) * Math.sin(cl) * s[1] + Math.sin(cb) * s[2];
                    if (dot > cos) {
                        hidden[y * MAP_WIDTH + Math.floorMod(x, MAP_WIDTH)] = true;
                    }
                }
            }
        }

        int[] cells = new int[hidden.length];
        int count = 0;
        for (int i = 0; i < hidden.length; i++) {
            if (hidden[i]) {
                cells[count++] = i;
            }
        }

        for (float[] channel : map) {
            for (int step = 32; step >= 1; step /= 2) {
                for (int pass = 0; pass < (step == 1 ? 400 : 80); pass++) {
                    for (int k = 0; k < count; k++) {
                        int i = cells[k];
                        int x = i % MAP_WIDTH;
                        int y = i / MAP_WIDTH;
                        float up = channel[Math.max(0, y - step) * MAP_WIDTH + x];
                        float down = channel[Math.min(MAP_HEIGHT - 1, y + step) * MAP_WIDTH + x];
                        float left = channel[y * MAP_WIDTH + Math.floorMod(x - step, MAP_WIDTH)];
                        float right = channel[y * MAP_WIDTH + Math.floorMod(x + step, MAP_WIDTH)];
                        channel[i] = (up + down + left + right) * 0.25F;
                    }
                }
            }
        }

        System.out.println("Filled in " + count + " cells round " + bright.size() + " bright stars and strays and " + deepSky.size() + " deep sky objects");
    }

    /** Marks the cells within 1.3 times a deep sky object's outline. */
    private static void hideOutline(boolean[] hidden, double[] thing) {
        double reach = thing[3] * 0.5 * 1.3;
        double l = Math.toDegrees(Math.atan2(thing[1], thing[0]));
        double b = Math.toDegrees(Math.asin(thing[2]));
        if (Math.abs(b) > MAP_LATITUDE + reach) {
            return;
        }

        int cells = (int)Math.ceil(reach / CELL / Math.max(0.1, Math.cos(Math.toRadians(Math.min(89.0, Math.abs(b) + reach))))) + 1;
        int rows = (int)Math.ceil(reach / CELL) + 1;
        int cx = (int)Math.floor((180.0 - l) / CELL);
        int cy = (int)Math.floor((MAP_LATITUDE - b) / CELL);
        double ra0 = Math.toRadians(thing[6]);
        double dec0 = Math.toRadians(thing[7]);
        double pa = Math.toRadians(thing[5]);
        double a = thing[3] * 0.5 * 1.3;
        double bb = thing[4] * 0.5 * 1.3;
        double[][] fromGalactic = transpose(TO_GALACTIC);
        for (int y = cy - rows; y <= cy + rows; y++) {
            if (y < 0 || y >= MAP_HEIGHT) {
                continue;
            }

            double cb = Math.toRadians(MAP_LATITUDE - (y + 0.5) * CELL);
            for (int x = cx - cells; x <= cx + cells; x++) {
                double cl = Math.toRadians(180.0 - (Math.floorMod(x, MAP_WIDTH) + 0.5) * CELL);
                double[] e = multiply(fromGalactic, new double[]{Math.cos(cb) * Math.cos(cl), Math.cos(cb) * Math.sin(cl), Math.sin(cb)});
                double ra = Math.atan2(e[1], e[0]);
                double dec = Math.asin(Math.max(-1.0, Math.min(1.0, e[2])));
                double cos = Math.sin(dec0) * Math.sin(dec) + Math.cos(dec0) * Math.cos(dec) * Math.cos(ra - ra0);
                if (cos <= 0.0) {
                    continue;
                }

                double east = Math.toDegrees(Math.cos(dec) * Math.sin(ra - ra0) / cos);
                double north = Math.toDegrees((Math.cos(dec0) * Math.sin(dec) - Math.sin(dec0) * Math.cos(dec) * Math.cos(ra - ra0)) / cos);
                double along = east * Math.sin(pa) + north * Math.cos(pa);
                double across = east * Math.cos(pa) - north * Math.sin(pa);
                if (along * along / (a * a) + across * across / (bb * bb) <= 1.0) {
                    hidden[y * MAP_WIDTH + Math.floorMod(x, MAP_WIDTH)] = true;
                }
            }
        }
    }

    private static double[][] transpose(double[][] m) {
        double[][] t = new double[3][3];
        for (int r = 0; r < 3; r++) {
            for (int c = 0; c < 3; c++) {
                t[c][r] = m[r][c];
            }
        }

        return t;
    }

    /**
     * Takes away the empty sky's own brightness, colour by colour: the middle value of the cells more than 40 degrees
     * from the galaxy's plane, and a little more so that what is left of the noise there goes as well. Fades the map out
     * over its last six degrees towards the top and the bottom.
     */
    private static void subtractSky(float[][] map) {
        int far = (int)Math.round((MAP_LATITUDE - 40.0) / CELL);
        for (int c = 0; c < 3; c++) {
            float[] channel = map[c];
            float[] empty = new float[2 * far * MAP_WIDTH];
            System.arraycopy(channel, 0, empty, 0, far * MAP_WIDTH);
            System.arraycopy(channel, (MAP_HEIGHT - far) * MAP_WIDTH, empty, far * MAP_WIDTH, far * MAP_WIDTH);
            Arrays.sort(empty);
            float sky = empty[empty.length / 2];
            float spread = sky - empty[empty.length / 4];
            float floor = sky + spread;
            System.out.printf(Locale.ROOT, "Empty sky, %s: %.4f, spread %.4f%n", new String[]{"red", "green", "blue"}[c], sky, spread);

            for (int y = 0; y < MAP_HEIGHT; y++) {
                double b = Math.abs(MAP_LATITUDE - (y + 0.5) * CELL);
                float fade = (float)smooth(MAP_LATITUDE, MAP_LATITUDE - 6.0, b);
                for (int x = 0; x < MAP_WIDTH; x++) {
                    int i = y * MAP_WIDTH + x;
                    channel[i] = Math.max(0.0F, channel[i] - floor) * fade;
                }
            }
        }
    }

    private static void writeMap(float[][] map, Path file) throws IOException {
        BufferedImage image = new BufferedImage(MAP_WIDTH, MAP_HEIGHT, BufferedImage.TYPE_INT_RGB);
        for (int y = 0; y < MAP_HEIGHT; y++) {
            for (int x = 0; x < MAP_WIDTH; x++) {
                int i = y * MAP_WIDTH + x;
                image.setRGB(x, y, srgb(map[0][i]) << 16 | srgb(map[1][i]) << 8 | srgb(map[2][i]));
            }
        }

        if (!ImageIO.write(image, "png", file.toFile())) {
            fail("could not write " + file);
        }
    }

    /** A value from 0 to 1 stored with the sRGB curve, so that the faint values keep their shades in eight bits. */
    private static int srgb(float v) {
        double c = Math.max(0.0, Math.min(1.0, v));
        double e = c <= 0.0031308 ? c * 12.92 : 1.055 * Math.pow(c, 1.0 / 2.4) - 0.055;
        return (int)Math.round(e * 255.0);
    }

    // ---------------------------------------------------------------- helpers

    private static double[] multiply(double[][] m, double[] v) {
        return new double[]{
            m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
            m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
            m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2]
        };
    }

    private static double smooth(double edge0, double edge1, double x) {
        double t = Math.max(0.0, Math.min(1.0, (x - edge0) / (edge1 - edge0)));
        return t * t * (3.0 - 2.0 * t);
    }

    private static void fail(String message) {
        System.err.println("SkyData: " + message);
        System.exit(1);
    }
}
