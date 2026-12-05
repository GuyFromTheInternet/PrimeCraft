package net.minecraft.client.renderer;

import java.awt.image.BufferedImage;
import java.io.BufferedInputStream;
import java.io.DataInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Locale;
import javax.imageio.ImageIO;

/**
 * The deep sky: the galaxies, star clusters and nebulae the eye can find, or that have names, where they are among the
 * stars, as big as they are and drawn from photographs of them. {@code tools/DeepSky.java} makes the three files from
 * public sources (credited in {@code sky/CREDITS.txt}):
 *
 * <ul>
 * <li>{@code sky/deep_sky.dat}: every object, with its names (Messier's and Caldwell's numbers, NGC and IC, its common
 * name), kind, place, size, magnitude, and its picture and how bright to draw it. Objects within a bigger one (the
 * nebulae in the Large Magellanic Cloud, say) are in its picture and have none of their own.</li>
 * <li>{@code sky/deep_sky_small.png} and {@code sky/deep_sky_large.png}: the pictures, 64 and 256 pixels across, 32 and
 * 8 to a row: each object in the middle of its own, north up and east to the left as the sky shows it, its stars taken
 * out (the catalogue's stars are drawn as stars) and the sky round it made black. A picture spans {@link Thing#tile}
 * degrees of the sky through its middle (it is a gnomonic projection, on the plane touching the sky there), and is
 * multiplied by {@link Thing#gain} to be drawn.</li>
 * </ul>
 */
final class DeepSkyCatalogue {
    static final int SMALL = 64;
    static final int LARGE = 256;
    private static final int SMALL_ROW = 32;
    private static final int LARGE_ROW = 8;
    /** Kinds, as tools/DeepSky.java numbers them. */
    static final String[] KINDS = new String[]{"galaxy", "globular cluster", "open cluster", "nebula", "planetary nebula", "supernova remnant", "group of galaxies", "star cloud"};

    static final class Thing {
        String id;
        String label;
        String[] aliases;
        int kind;
        /** Right ascension and declination, in degrees. */
        float rightAscension;
        float declination;
        /** Its length and width, in degrees, and the angle of its length from north through east. */
        float major;
        float minor;
        float angle;
        float magnitude;
        /** 0 for a small picture, 1 for a large one, -1 for none. */
        int sheet;
        int index;
        float tile;
        float gain;
    }

    final List<Thing> things = new ArrayList<>();
    /** The pictures, each SMALL or LARGE pixels square, one after another, red, green and blue bytes on the sRGB curve. */
    byte[] small = new byte[0];
    byte[] large = new byte[0];
    int smallCount;
    int largeCount;

    /** Reads the catalogue, and the pictures too if asked. */
    DeepSkyCatalogue(boolean pictures) throws IOException {
        try (DataInputStream in = new DataInputStream(open("/sky/deep_sky.dat"))) {
            if (in.readInt() != 1) {
                throw new IOException("sky/deep_sky.dat is not version 1");
            }

            int count = in.readInt();
            for (int i = 0; i < count; i++) {
                Thing t = new Thing();
                t.id = in.readUTF();
                t.label = in.readUTF();
                String aliases = in.readUTF();
                t.aliases = aliases.isEmpty() ? new String[0] : aliases.split(",");
                t.kind = in.readByte();
                t.rightAscension = in.readFloat();
                t.declination = in.readFloat();
                t.major = in.readFloat();
                t.minor = in.readFloat();
                t.angle = in.readFloat();
                t.magnitude = in.readFloat();
                t.sheet = in.readByte();
                t.index = in.readShort();
                t.tile = in.readFloat();
                t.gain = in.readFloat();
                this.things.add(t);
                if (t.sheet == 0) {
                    this.smallCount = Math.max(this.smallCount, t.index + 1);
                } else if (t.sheet == 1) {
                    this.largeCount = Math.max(this.largeCount, t.index + 1);
                }
            }
        }

        if (pictures) {
            this.small = readSheet("/sky/deep_sky_small.png", SMALL, SMALL_ROW, this.smallCount);
            this.large = readSheet("/sky/deep_sky_large.png", LARGE, LARGE_ROW, this.largeCount);
        }
    }

    /** The pictures of a sheet, size pixels square and perRow to a row, as one picture after another. */
    private static byte[] readSheet(String path, int size, int perRow, int count) throws IOException {
        BufferedImage sheet;
        try (InputStream in = open(path)) {
            sheet = ImageIO.read(in);
        }

        int rows = (count + perRow - 1) / perRow;
        if (sheet == null || sheet.getWidth() < Math.min(count, perRow) * size || sheet.getHeight() < rows * size) {
            throw new IOException(path + " is too small for its " + count + " pictures");
        }

        byte[] out = new byte[count * size * size * 3];
        int[] row = new int[size];
        for (int i = 0; i < count; i++) {
            int x0 = i % perRow * size;
            int y0 = i / perRow * size;
            for (int y = 0; y < size; y++) {
                sheet.getRGB(x0, y0 + y, size, 1, row, 0, size);
                int o = (i * size * size + y * size) * 3;
                for (int x = 0; x < size; x++) {
                    out[o + x * 3] = (byte)(row[x] >> 16);
                    out[o + x * 3 + 1] = (byte)(row[x] >> 8);
                    out[o + x * 3 + 2] = (byte)row[x];
                }
            }
        }

        return out;
    }

    /**
     * Finds an object by any of its names, as written in the catalogue or nearly (case, spaces and leading zeros
     * aside: "m31", "M 31", "NGC 224", "ngc0224", "Andromeda Galaxy" all find the same); null if none.
     */
    Thing find(String name) {
        String key = key(name);
        for (Thing t : this.things) {
            if (key(t.id).equals(key) || key(t.label).equals(key)) {
                return t;
            }

            for (String alias : t.aliases) {
                if (key(alias).equals(key)) {
                    return t;
                }
            }
        }

        // A common name may be given without the number before it in the label.
        for (Thing t : this.things) {
            if (key(t.label).endsWith(key) && key.length() >= 4) {
                return t;
            }
        }

        return null;
    }

    /** The objects of a kind, or all of them (kind -1), brightest first. */
    List<Thing> list(int kind) {
        List<Thing> out = new ArrayList<>();
        for (Thing t : this.things) {
            if (kind < 0 || t.kind == kind) {
                out.add(t);
            }
        }

        Collections.sort(out, (a, b) -> Float.compare(a.magnitude, b.magnitude));
        return out;
    }

    private static String key(String name) {
        String s = name.toLowerCase(Locale.ROOT).replaceAll("[^a-z0-9]", "");
        // "ngc0224" and "ngc224" alike: drop the zeros that start a number.
        return s.replaceAll("(?<=[a-z])0+(?=[0-9])", "");
    }

    private static InputStream open(String path) throws IOException {
        InputStream in = DeepSkyCatalogue.class.getResourceAsStream(path);
        if (in == null) {
            throw new IOException(path + " is missing");
        }

        return new BufferedInputStream(in);
    }
}
