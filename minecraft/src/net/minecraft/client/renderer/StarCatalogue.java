package net.minecraft.client.renderer;

import java.awt.image.BufferedImage;
import java.io.BufferedInputStream;
import java.io.DataInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.util.Arrays;
import java.util.Random;
import javax.imageio.ImageIO;

/**
 * The night sky as it really is, worked out once when the game starts from two files that {@code tools/SkyData.java}
 * makes from public sources (credited in {@code sky/CREDITS.txt}).
 *
 * <ul>
 * <li>{@code sky/stars.dat}: every star of the Hipparcos Catalogue to magnitude 8, forty-one thousand of them, each
 * where it is with its real brightness and colour, so that all the constellations are there to find. The faintest are
 * only just to be seen, as the faintest are to the eye under a dark sky.</li>
 * <li>{@code sky/milky_way.png}: the Milky Way from ESO's photograph of the whole sky, the light of its countless stars
 * too faint to see one by one, with the dark lanes of dust, the star clouds and the pink nebulae among them, and the
 * Magellanic Clouds and the Andromeda galaxy. Most of its light is drawn as a glow over the sky's pixels
 * ({@code sky/milky_way.fsh}); the rest as a hundred thousand or so single pixels scattered by the same map, thick
 * where it is bright, which give it the grain of a cloud of stars. The galaxies, clusters and nebulae big enough for
 * the map to hold are taken out of it, as they are drawn on their own:</li>
 * <li>the deep sky ({@link DeepSkyCatalogue}): six hundred and more galaxies, star clusters and nebulae, each drawn
 * from its own photograph.</li>
 * </ul>
 *
 * <p>Directions are in the frame that turns with the sun (see {@link SkyRenderer}): the pole the sky turns about is -x
 * (north) and the sun stands at +y. The sun is put among the stars where it stands in late June, so the night sky
 * starts as a summer one with the bright middle of the Milky Way high at midnight; {@link StarField} turns it on
 * through the year.
 */
final class StarCatalogue {
    /** Sprite kinds, as {@code stars.vsh} and {@code stars.fsh} draw them: a big sparkle, a cross with dim corners, a cross, one pixel, and one steady pixel of the Milky Way's grain. */
    static final int GREAT = 0;
    static final int BRIGHT = 1;
    static final int SHINING = 2;
    static final int POINT = 3;
    static final int GLOW = 4;
    /** The Milky Way's map: a quarter of a degree a pixel, the top row 60 degrees north of the galaxy's plane, the middle column towards its centre. */
    static final int MAP_WIDTH = 1440;
    static final int MAP_HEIGHT = 480;
    static final float MAP_LATITUDE = 60.0F;
    /** How bright the Milky Way is drawn, against the photo its map is from. */
    static final float MILKY_WAY = 0.75F;
    /** The share of the Milky Way's light drawn as single pixels; the rest is its glow. */
    static final float GRAIN = 0.3F;
    /** Where the sun stands among the stars, in degrees of right ascension. */
    private static final double SUN_RIGHT_ASCENSION = 86.4;
    /** The faintest stars drawn. */
    private static final float FAINTEST = 8.0F;
    /** The sky's pixels to a degree at the normal field of view, 540 of them over 70 degrees: how many a cell of the map covers. */
    private static final float PIXELS_PER_DEGREE = 540.0F / 70.0F;
    /** Colour indexes, and the colour of a star of each: blue-white through white and yellow to orange and red. */
    private static final float[] COLOR_INDEXES = new float[]{-0.33F, -0.15F, 0.0F, 0.15F, 0.3F, 0.45F, 0.6F, 0.8F, 1.0F, 1.2F, 1.4F, 1.6F, 1.85F, 2.05F};
    private static final float[] COLORS = new float[]{
        0.61F, 0.69F, 1.0F, 0.7F, 0.77F, 1.0F, 0.8F, 0.85F, 1.0F, 0.9F, 0.92F, 1.0F, 0.97F, 0.97F, 1.0F, 1.0F, 0.97F, 0.92F, 1.0F, 0.94F, 0.84F,
        1.0F, 0.89F, 0.75F, 1.0F, 0.85F, 0.66F, 1.0F, 0.8F, 0.58F, 1.0F, 0.76F, 0.51F, 1.0F, 0.71F, 0.44F, 1.0F, 0.65F, 0.37F, 1.0F, 0.61F, 0.33F
    };
    /** From the sRGB curve the map is stored with to its values. */
    private static final float[] FROM_SRGB = new float[256];

    float[] directions = new float[3 * 300000];
    byte[] colors = new byte[4 * 300000];
    byte[] looks = new byte[4 * 300000];
    int count;
    /** The Milky Way's map as it is stored: red, green and blue bytes on the sRGB curve, the top row first. */
    final byte[] milkyWay = new byte[MAP_WIDTH * MAP_HEIGHT * 3];
    /** The galaxy's frame: towards its centre, towards longitude 90 degrees (Cygnus), and its north pole. */
    final double[] centre = new double[3];
    final double[] side = new double[3];
    final double[] pole = new double[3];
    final DeepSkyCatalogue deepSky;
    private final Random random = new Random(1572L);
    private final double[] v = new double[3];
    private final float[] color = new float[3];

    static {
        for (int i = 0; i < 256; i++) {
            double e = i / 255.0;
            FROM_SRGB[i] = (float)(e <= 0.04045 ? e / 12.92 : Math.pow((e + 0.055) / 1.055, 2.4));
        }
    }

    StarCatalogue() {
        // The middle of the galaxy and its north pole, as the IAU defines them (J2000).
        equatorial(17.7603, -28.936, this.centre);
        equatorial(12.8573, 27.128, this.pole);
        this.side[0] = this.pole[1] * this.centre[2] - this.pole[2] * this.centre[1];
        this.side[1] = this.pole[2] * this.centre[0] - this.pole[0] * this.centre[2];
        this.side[2] = this.pole[0] * this.centre[1] - this.pole[1] * this.centre[0];

        try {
            this.readStars();
            this.readMilkyWay();
            this.deepSky = new DeepSkyCatalogue(true);
        } catch (IOException e) {
            throw new RuntimeException("Could not read the sky's data", e);
        }

        this.milkyWayGrain();
    }

    /** The direction of a right ascension (hours) and declination (degrees), in the frame that turns with the sun. */
    static void equatorial(double rightAscension, double declination, double[] out) {
        double a = Math.toRadians(rightAscension * 15.0 - SUN_RIGHT_ASCENSION);
        double d = Math.toRadians(declination);
        out[0] = -Math.sin(d);
        out[1] = Math.cos(d) * Math.cos(a);
        out[2] = -Math.cos(d) * Math.sin(a);
    }

    /**
     * The directions east (of increasing right ascension) and north from a right ascension (hours) and declination
     * (degrees), along the sky, in the frame that turns with the sun: six numbers, east then north.
     */
    static void eastAndNorth(double rightAscension, double declination, double[] out) {
        double a = Math.toRadians(rightAscension * 15.0 - SUN_RIGHT_ASCENSION);
        double d = Math.toRadians(declination);
        out[0] = 0.0;
        out[1] = -Math.sin(a);
        out[2] = -Math.cos(a);
        out[3] = -Math.cos(d);
        out[4] = -Math.sin(d) * Math.cos(a);
        out[5] = Math.sin(d) * Math.sin(a);
    }

    /** The direction of a galactic longitude and latitude given by their cosines and sines. */
    private void galactic(double cl, double sl, double cb, double sb, double[] out) {
        for (int i = 0; i < 3; i++) {
            out[i] = cb * (cl * this.centre[i] + sl * this.side[i]) + sb * this.pole[i];
        }
    }

    private static InputStream open(String path) throws IOException {
        InputStream in = StarCatalogue.class.getResourceAsStream(path);
        if (in == null) {
            throw new IOException(path + " is missing");
        }

        return new BufferedInputStream(in);
    }

    // ---------------------------------------------------------------- the stars

    /** The stars, brightest first: right ascension and declination in degrees, magnitude V times 100, and colour index B-V times 1000 (or none). */
    private void readStars() throws IOException {
        try (DataInputStream in = new DataInputStream(open("/sky/stars.dat"))) {
            int stars = in.readInt();
            for (int i = 0; i < stars; i++) {
                float rightAscension = in.readFloat();
                float declination = in.readFloat();
                float magnitude = in.readShort() / 100.0F;
                short index = in.readShort();
                if (magnitude > FAINTEST) {
                    break;
                }

                equatorial(rightAscension / 15.0, declination, this.v);
                // Faint stars show less of their colour, as they do to the eye.
                float pale = 0.1F + 0.35F * clamp((magnitude - 2.0F) / 5.0F);
                this.addStar(this.v, magnitude, index == Short.MIN_VALUE ? 0.6F : index / 1000.0F, pale);
            }
        }
    }

    /** A star of a magnitude and colour index, its colour paled towards white by a share. */
    private void addStar(double[] dir, float magnitude, float colorIndex, float pale) {
        int kind = magnitude < 0.5F ? GREAT : (magnitude < 1.5F ? BRIGHT : (magnitude < 2.5F ? SHINING : POINT));
        float brightness = kind == POINT ? Math.min(brightnessOf(magnitude), 0.95F) : 1.0F;
        this.colorOf(colorIndex, pale);
        this.add(dir, this.color[0], this.color[1], this.color[2], brightness, kind, clamp((magnitude + 1.5F) / 8.0F));
    }

    /**
     * How bright a star of a magnitude is as one pixel: full at magnitude 2.5, and only a little more than half as bright
     * for each magnitude on, where the light is two and a half times less. The eye sees the faint stars so, brighter
     * than their light would make them, and the screen has few shades for them besides.
     */
    private static float brightnessOf(float magnitude) {
        return (float)Math.pow(10.0, -0.2 * (magnitude - 2.5));
    }

    /** Puts the colour of a star of a colour index into {@link #color}, paled towards white by a share. */
    private void colorOf(float colorIndex, float pale) {
        float[] x = COLOR_INDEXES;
        int i = 0;
        while (i < x.length - 2 && colorIndex > x[i + 1]) {
            i++;
        }

        float t = clamp((colorIndex - x[i]) / (x[i + 1] - x[i]));

        for (int k = 0; k < 3; k++) {
            float value = COLORS[i * 3 + k] + (COLORS[i * 3 + 3 + k] - COLORS[i * 3 + k]) * t;
            this.color[k] = value + (1.0F - value) * pale;
        }
    }

    /**
     * Adds one point: its direction (made a unit vector), colour, brightness (0 to 1 as a pixel), sprite kind, and how
     * faint it is (0 for the brightest, 1 for the faintest), which sets how dark the sky must be for it to come out.
     */
    private void add(double[] dir, float r, float g, float b, float brightness, int kind, float faint) {
        if (this.count * 3 >= this.directions.length) {
            this.directions = Arrays.copyOf(this.directions, this.directions.length * 2);
            this.colors = Arrays.copyOf(this.colors, this.colors.length * 2);
            this.looks = Arrays.copyOf(this.looks, this.looks.length * 2);
        }

        double length = Math.sqrt(dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]);
        int i = this.count++;
        this.directions[i * 3] = (float)(dir[0] / length);
        this.directions[i * 3 + 1] = (float)(dir[1] / length);
        this.directions[i * 3 + 2] = (float)(dir[2] / length);
        this.colors[i * 4] = toByte(r);
        this.colors[i * 4 + 1] = toByte(g);
        this.colors[i * 4 + 2] = toByte(b);
        this.colors[i * 4 + 3] = toByte(brightness);
        // Kind, faintness, and the phase and speed of its twinkling.
        this.looks[i * 4] = (byte)kind;
        this.looks[i * 4 + 1] = toByte(faint);
        this.looks[i * 4 + 2] = (byte)this.random.nextInt(256);
        this.looks[i * 4 + 3] = (byte)this.random.nextInt(256);
    }

    // ---------------------------------------------------------------- the Milky Way

    private void readMilkyWay() throws IOException {
        BufferedImage map;
        try (InputStream in = open("/sky/milky_way.png")) {
            map = ImageIO.read(in);
        }

        if (map == null || map.getWidth() != MAP_WIDTH || map.getHeight() != MAP_HEIGHT) {
            throw new IOException("sky/milky_way.png is not a " + MAP_WIDTH + " by " + MAP_HEIGHT + " picture");
        }

        int[] row = new int[MAP_WIDTH];
        for (int y = 0; y < MAP_HEIGHT; y++) {
            map.getRGB(0, y, MAP_WIDTH, 1, row, 0, MAP_WIDTH);
            for (int x = 0; x < MAP_WIDTH; x++) {
                int i = (y * MAP_WIDTH + x) * 3;
                this.milkyWay[i] = (byte)(row[x] >> 16);
                this.milkyWay[i + 1] = (byte)(row[x] >> 8);
                this.milkyWay[i + 2] = (byte)row[x];
            }
        }
    }

    /**
     * The Milky Way's grain: its share of the light of each cell of the map, as single pixels scattered over the cell.
     * They are brighter where it is bright, and thicker yet, so that its bright clouds are crowded with them while its
     * faint edges hold only a few; their colour is the cell's, with a little of a star's own.
     */
    private void milkyWayGrain() {
        float cellPixels = (0.25F * PIXELS_PER_DEGREE) * (0.25F * PIXELS_PER_DEGREE);

        for (int y = 0; y < MAP_HEIGHT; y++) {
            double north = Math.toRadians(MAP_LATITUDE - y * 0.25);
            double south = Math.toRadians(MAP_LATITUDE - (y + 1) * 0.25);
            float area = cellPixels * (float)Math.cos((north + south) * 0.5);
            for (int x = 0; x < MAP_WIDTH; x++) {
                int i = (y * MAP_WIDTH + x) * 3;
                float r = FROM_SRGB[this.milkyWay[i] & 0xFF];
                float g = FROM_SRGB[this.milkyWay[i + 1] & 0xFF];
                float b = FROM_SRGB[this.milkyWay[i + 2] & 0xFF];
                float light = (0.2126F * r + 0.7152F * g + 0.0722F * b) * MILKY_WAY;
                if (light < 0.001F) {
                    continue;
                }

                float each = 0.05F + 0.5F * (float)Math.sqrt(light);
                float points = GRAIN * light * area / each;
                int n = (int)points + (this.random.nextFloat() < points - (int)points ? 1 : 0);
                float most = Math.max(r, Math.max(g, b));
                // Faint cells' colours are mostly noise, so their grain is near white.
                float hue = clamp(light / 0.03F);

                for (int k = 0; k < n; k++) {
                    double l = Math.toRadians(180.0 - (x + this.random.nextDouble()) * 0.25);
                    double sb = Math.sin(south) + (Math.sin(north) - Math.sin(south)) * this.random.nextDouble();
                    this.galactic(Math.cos(l), Math.sin(l), Math.sqrt(1.0 - sb * sb), sb, this.v);
                    this.colorOf((float)(0.6 + this.random.nextGaussian() * 0.3), 0.7F);
                    float brightness = each * (0.6F + 0.8F * this.random.nextFloat());
                    this.add(
                        this.v,
                        this.color[0] * lerp(1.0F, r / most, hue),
                        this.color[1] * lerp(1.0F, g / most, hue),
                        this.color[2] * lerp(1.0F, b / most, hue),
                        brightness,
                        GLOW,
                        1.0F
                    );
                }
            }
        }
    }

    private static float lerp(float a, float b, float t) {
        return a + (b - a) * t;
    }

    private static float clamp(float v) {
        return v < 0.0F ? 0.0F : (v > 1.0F ? 1.0F : v);
    }

    private static byte toByte(float v) {
        return (byte)Math.round(clamp(v) * 255.0F);
    }
}
