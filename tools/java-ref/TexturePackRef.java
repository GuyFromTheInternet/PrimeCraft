import java.awt.image.BufferedImage;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.InputStream;
import java.lang.reflect.Field;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.Base64;
import java.util.List;
import java.util.zip.CRC32;
import java.util.zip.DeflaterOutputStream;
import java.util.zip.ZipEntry;
import java.util.zip.ZipOutputStream;
import javax.imageio.IIOImage;
import javax.imageio.ImageIO;
import javax.imageio.ImageWriteParam;
import javax.imageio.ImageWriter;
import javax.imageio.stream.ImageOutputStream;
import net.minecraft.client.CrashReport;
import net.minecraft.client.Minecraft;
import net.minecraft.client.Options;
import net.minecraft.client.skins.DefaultTexturePack;
import net.minecraft.client.skins.FileTexturePack;
import net.minecraft.client.skins.TexturePack;
import net.minecraft.client.skins.TexturePackRepository;

/**
 * Prints reference data from the Java PrimeCraft's texture packs, and from the way it reads images, for pc-assets'
 * parity test (crates/assets/tests/texture_pack_parity.rs) and pc-assets' image tables.
 *
 * Every image is read as the game reads textures: ImageIO.read, then BufferedImage.getRGB. The images are made here
 * (PNG chunks written by hand, so every colour type, bit depth and transparency chunk is covered); no texture of the
 * game is read. The texture packs are zips made here in a temporary folder, read by the game's own
 * TexturePackRepository.
 *
 * Lines:
 *   lut8 <256 values>                 getRGB of an 8-bit gray PNG holding every value: the linear-gray table
 *   starts <kind> <256 values>        for 16-bit samples (gray, color, alpha): the first sample that reads as each
 *                                     8-bit value, from a PNG holding all 65536
 *   png <name> <base64>               a PNG, then one of
 *   argb <w> <h> <pixels>             what getRGB gives for it, or
 *   unreadable                        ImageIO.read gave null or threw
 *   file <name> <base64> | dir <name> what texturepacks/ holds, in the order it was written
 *   pack <i> <class> <name> <desc1> <desc2> <id-format>   getAll() in order; strings quoted, "-" for null
 *   icon <i> <w> <h> <pixels> | icon <i> none | icon <i> default
 *   selected <name>                   the selected pack's name after the repository is made, or after select <i>
 *   select <i> <changed> <options.skin>
 *   replaces <path> <bool>            the selected pack's replaces(path)
 *   resource <path> <base64|->        the selected pack's own getResource(path), "-" when it falls back on the game's
 *
 * Run (the LWJGL jars are only there to load Minecraft):
 *   JAVA="C:/Program Files/Java/jdk-25/bin/java.exe"
 *   L=D:/Downoloads/MinecraftMod/libraries/org/lwjgl
 *   CP="D:/Downoloads/MinecraftMod/minecraft/bin;D:/Downoloads/MinecraftMod/minecraft/jars/deobfuscated.jar;$L/lwjgl/3.4.3/lwjgl-3.4.3.jar;$L/lwjgl-glfw/3.4.3/lwjgl-glfw-3.4.3.jar"
 *   "$JAVA" -Duser.language=en -Duser.country=US -cp "$CP" tools/java-ref/TexturePackRef.java | gzip -9n > crates/assets/tests/data/texture_packs.txt.gz
 *   "$JAVA" -cp "$CP" tools/java-ref/TexturePackRef.java tables > crates/assets/src/image_io/tables.rs
 */
public class TexturePackRef {
    static final StringBuilder out = new StringBuilder();

    public static void main(String[] args) throws Exception {
        if (args.length > 0 && args[0].equals("tables")) {
            tables();
        } else {
            luts();
            pngs();
            repository();
        }
        System.out.print(out);
    }

    // ------------------------------------------------------------------------------------------------ images

    static int[] read(byte[] png) {
        try {
            BufferedImage im = ImageIO.read(new ByteArrayInputStream(png));
            if (im == null) {
                return null;
            }
            int w = im.getWidth(), h = im.getHeight();
            int[] px = im.getRGB(0, 0, w, h, null, 0, w);
            int[] r = new int[px.length + 2];
            r[0] = w;
            r[1] = h;
            System.arraycopy(px, 0, r, 2, px.length);
            return r;
        } catch (Exception e) {
            return null;
        }
    }

    static int[] lut8() throws Exception {
        byte[] row = new byte[257];
        for (int v = 0; v < 256; v++) row[v + 1] = (byte) v;
        int[] px = read(png(256, 1, 8, 0, row));
        int[] lut = new int[256];
        for (int v = 0; v < 256; v++) lut[v] = px[2 + v] & 0xff;
        return lut;
    }

    /** Every 16-bit value, in a 256 x 256 image of the colour type, each channel read through `channel`. */
    static int[] starts(String kind) throws Exception {
        int colorType = kind.equals("gray") ? 0 : kind.equals("color") ? 2 : 6;
        int channels = colorType == 0 ? 1 : colorType == 2 ? 3 : 4;
        ByteArrayOutputStream rows = new ByteArrayOutputStream();
        for (int y = 0; y < 256; y++) {
            rows.write(0);
            for (int x = 0; x < 256; x++) {
                int v = y * 256 + x;
                for (int c = 0; c < channels; c++) {
                    int s = kind.equals("alpha") && c < 3 ? 0xffff : v;
                    rows.write(s >>> 8);
                    rows.write(s);
                }
            }
        }
        int[] px = read(png(256, 256, 16, colorType, rows.toByteArray()));
        int[] starts = new int[256];
        java.util.Arrays.fill(starts, -1);
        int last = -1;
        for (int v = 0; v < 65536; v++) {
            int argb = px[2 + v];
            int got = kind.equals("alpha") ? argb >>> 24 : (argb >> 16) & 0xff;
            if (got < last) throw new IllegalStateException(kind + " is not monotonic at " + v);
            if (got != last) {
                if (got != last + 1) throw new IllegalStateException(kind + " skips to " + got + " at " + v);
                starts[got] = v;
                last = got;
            }
        }
        return starts;
    }

    static void luts() throws Exception {
        out.append("lut8");
        for (int v : lut8()) out.append(' ').append(v);
        out.append('\n');
        for (String kind : new String[]{"gray", "color", "alpha"}) {
            out.append("starts ").append(kind);
            for (int v : starts(kind)) out.append(' ').append(v);
            out.append('\n');
        }
    }

    /** The tables pc-assets reads PNGs with, as Rust source. */
    static void tables() throws Exception {
        out.append("//! The tables Java's image reading gives 8-bit and 16-bit gray samples, as `BufferedImage.getRGB` reads them\n");
        out.append("//! through Java's linear-gray colour space. Generated by `tools/java-ref/TexturePackRef.java tables`; do not edit.\n\n");
        out.append("/// The 8-bit sRGB value of each 8-bit linear gray sample.\n");
        out.append("pub(super) static GRAY8: [u8; 256] = [");
        int[] lut = lut8();
        for (int v = 0; v < 256; v++) out.append(v % 16 == 0 ? "\n    " : " ").append(lut[v]).append(',');
        out.append("\n];\n\n");
        out.append("/// The first 16-bit linear gray sample that reads as each 8-bit sRGB value.\n");
        out.append("pub(super) static GRAY16_STARTS: [u16; 256] = [");
        int[] starts = starts("gray");
        for (int v = 0; v < 256; v++) out.append(v % 16 == 0 ? "\n    " : " ").append(starts[v]).append(',');
        out.append("\n];\n");
    }

    static void u32(ByteArrayOutputStream o, int v) {
        o.write(v >>> 24);
        o.write(v >>> 16);
        o.write(v >>> 8);
        o.write(v);
    }

    static void chunk(ByteArrayOutputStream o, String type, byte[] data) {
        u32(o, data.length);
        byte[] t = type.getBytes(StandardCharsets.US_ASCII);
        CRC32 c = new CRC32();
        c.update(t);
        c.update(data);
        o.write(t, 0, 4);
        o.write(data, 0, data.length);
        u32(o, (int) c.getValue());
    }

    /** A PNG with the given rows (each with its filter byte), and extra chunks (type, data, ...) before IDAT. */
    static byte[] png(int w, int h, int depth, int color, byte[] rows, Object... extra) throws Exception {
        ByteArrayOutputStream o = new ByteArrayOutputStream();
        o.write(new byte[]{(byte) 137, 80, 78, 71, 13, 10, 26, 10});
        ByteArrayOutputStream ih = new ByteArrayOutputStream();
        u32(ih, w);
        u32(ih, h);
        ih.write(depth);
        ih.write(color);
        ih.write(0);
        ih.write(0);
        ih.write(0);
        chunk(o, "IHDR", ih.toByteArray());
        for (int i = 0; i + 1 < extra.length; i += 2) chunk(o, (String) extra[i], (byte[]) extra[i + 1]);
        ByteArrayOutputStream z = new ByteArrayOutputStream();
        DeflaterOutputStream d = new DeflaterOutputStream(z);
        d.write(rows);
        d.close();
        chunk(o, "IDAT", z.toByteArray());
        chunk(o, "IEND", new byte[0]);
        return o.toByteArray();
    }

    static byte[] b(int... v) {
        byte[] r = new byte[v.length];
        for (int i = 0; i < v.length; i++) r[i] = (byte) v[i];
        return r;
    }

    static void png(String name, byte[] png) {
        out.append("png ").append(name).append(' ').append(Base64.getEncoder().encodeToString(png)).append('\n');
        int[] px = read(png);
        if (px == null) {
            out.append("unreadable\n");
            return;
        }
        out.append("argb ").append(px[0]).append(' ').append(px[1]);
        for (int i = 2; i < px.length; i++) out.append(' ').append(String.format("%08x", px[i]));
        out.append('\n');
    }

    /** An image written by ImageIO itself, interlaced (Adam7) if asked. */
    static byte[] written(BufferedImage image, boolean interlaced) throws Exception {
        ImageWriter writer = ImageIO.getImageWritersByFormatName("png").next();
        ByteArrayOutputStream bo = new ByteArrayOutputStream();
        try (ImageOutputStream ios = ImageIO.createImageOutputStream(bo)) {
            writer.setOutput(ios);
            ImageWriteParam param = writer.getDefaultWriteParam();
            if (interlaced) {
                param.setProgressiveMode(ImageWriteParam.MODE_DEFAULT);
            }
            writer.write(null, new IIOImage(image, null, null), param);
        }
        writer.dispose();
        return bo.toByteArray();
    }

    static void pngs() throws Exception {
        png("gray1", png(9, 1, 1, 0, b(0, 0b10100110, 0b10000000)));
        png("gray2", png(5, 1, 2, 0, b(0, 0b00011011, 0b11000000)));
        png("gray4", png(4, 1, 4, 0, b(0, 0x05, 0xaf)));
        png("gray8", png(5, 1, 8, 0, b(0, 0, 1, 64, 127, 255)));
        png("gray16", png(4, 1, 16, 0, b(0, 0, 0, 0x12, 0x34, 0x80, 0, 0xff, 0xff)));
        png("gray1-trns", png(4, 1, 1, 0, b(0, 0b10100000), "tRNS", b(0, 1)));
        png("gray1-trns0", png(4, 1, 1, 0, b(0, 0b10100000), "tRNS", b(0, 0)));
        png("gray2-trns", png(4, 1, 2, 0, b(0, 0b00011011), "tRNS", b(0, 2)));
        png("gray2-trns85", png(4, 1, 2, 0, b(0, 0b00011011), "tRNS", b(0, 85)));
        png("gray4-trns", png(4, 1, 4, 0, b(0, 0x01, 0x23), "tRNS", b(0, 0x22)));
        png("gray8-trns", png(4, 1, 8, 0, b(0, 0, 64, 127, 255), "tRNS", b(0, 127)));
        png("gray16-trns", png(2, 1, 16, 0, b(0, 0x12, 0x34, 0x80, 0), "tRNS", b(0x12, 0x34)));
        png("ga8", png(4, 1, 8, 4, b(0, 127, 0, 127, 0x55, 30, 0xaa, 200, 0xff)));
        png("ga16", png(4, 1, 16, 4, b(0, 0x80, 0, 0, 0, 0x80, 0, 0x55, 0x55, 0x12, 0x34, 0xaa, 0xab, 0xff, 0x7f, 0xff, 0x7f)));
        png("ga8-trns-ignored", png(1, 1, 8, 4, b(0, 9, 9), "tRNS", b(0, 9)));
        png("rgb8", png(2, 1, 8, 2, b(0, 1, 2, 3, 250, 128, 0)));
        png("rgb8-trns", png(2, 1, 8, 2, b(0, 1, 2, 3, 4, 5, 6), "tRNS", b(0, 1, 0, 2, 0, 3)));
        png("rgb16", png(3, 1, 16, 2, b(0, 0x12, 0x34, 0x80, 0x80, 0xff, 0x7f, 0, 0x80, 0x7f, 0x80, 0xfe, 0x80, 0, 0x7f, 0x01, 0x01, 0xfe, 0xff)));
        png("rgb16-trns", png(2, 1, 16, 2, b(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12), "tRNS", b(1, 2, 3, 4, 5, 6)));
        png("rgba8", png(2, 1, 8, 6, b(0, 1, 2, 3, 0, 250, 128, 0, 77)));
        png("rgba16", png(2, 1, 16, 6, b(0, 0x12, 0x34, 0x80, 0x80, 0xff, 0x7f, 0x7f, 0x80, 1, 2, 3, 4, 5, 6, 0x80, 0x7f)));
        Object[] plte = {"PLTE", b(10, 20, 30, 40, 50, 60, 70, 80, 90)};
        png("pal8", png(3, 1, 8, 3, b(0, 0, 1, 2), plte));
        png("pal8-short", png(4, 1, 8, 3, b(0, 0, 1, 2, 200), plte));
        png("pal8-trns", png(3, 1, 8, 3, b(0, 0, 1, 2), "PLTE", b(10, 20, 30, 40, 50, 60, 70, 80, 90), "tRNS", b(0, 0x80)));
        png("pal8-trns-full", png(3, 1, 8, 3, b(0, 0, 1, 2), "PLTE", b(10, 20, 30, 40, 50, 60, 70, 80, 90), "tRNS", b(1, 2, 3)));
        png("pal1", png(3, 1, 1, 3, b(0, 0b10100000), "PLTE", b(10, 20, 30, 40, 50, 60)));
        png("pal2", png(4, 1, 2, 3, b(0, 0b00011011), "PLTE", b(10, 20, 30, 40, 50, 60, 70, 80, 90, 1, 2, 3)));
        png("pal2-short", png(4, 1, 2, 3, b(0, 0b00011011), plte));
        png("pal4", png(3, 1, 4, 3, b(0, 0x01, 0x20), plte));
        png("pal4-short-trns", png(4, 1, 4, 3, b(0, 0x01, 0x2f), "PLTE", b(10, 20, 30, 40, 50, 60, 70, 80, 90), "tRNS", b(0x40)));
        png("gray8-gama", png(2, 1, 8, 0, b(0, 64, 200), "gAMA", b(0, 0, 0xaf, 0xc8)));
        png("gray8-srgb", png(2, 1, 8, 0, b(0, 64, 200), "sRGB", b(0)));
        png("gray8-sbit", png(2, 1, 8, 0, b(0, 64, 200), "sBIT", b(5)));
        png("rgb8-gama", png(1, 1, 8, 2, b(0, 100, 150, 200), "gAMA", b(0, 0, 0xaf, 0xc8)));
        // Filters: sub, up, average and Paeth, on an RGBA image.
        png("filters", png(2, 4, 8, 6, b(
            1, 10, 20, 30, 255, 5, 5, 5, 0,
            2, 1, 2, 3, 0, 4, 5, 6, 7,
            3, 100, 100, 100, 100, 50, 50, 50, 50,
            4, 9, 8, 7, 6, 5, 4, 3, 2)));
        png("not-a-png", b(1, 2, 3, 4, 5, 6, 7, 8, 9, 10));
        byte[] truncated = png(2, 1, 8, 2, b(0, 1, 2, 3, 4, 5, 6));
        png("truncated", java.util.Arrays.copyOf(truncated, truncated.length - 20));

        BufferedImage argb = new BufferedImage(5, 5, BufferedImage.TYPE_INT_ARGB);
        for (int y = 0; y < 5; y++) for (int x = 0; x < 5; x++) argb.setRGB(x, y, (x * 50) << 24 | (y * 60) << 16 | (x * y * 10) << 8 | 77);
        png("adam7-rgba", written(argb, true));
        BufferedImage gray = new BufferedImage(5, 3, BufferedImage.TYPE_BYTE_GRAY);
        for (int y = 0; y < 3; y++) for (int x = 0; x < 5; x++) gray.getRaster().setSample(x, y, 0, x * 60 + y);
        png("adam7-gray", written(gray, true));
        png("written-gray", written(gray, false));
        BufferedImage gray16 = new BufferedImage(3, 2, BufferedImage.TYPE_USHORT_GRAY);
        for (int y = 0; y < 2; y++) for (int x = 0; x < 3; x++) gray16.getRaster().setSample(x, y, 0, x * 20000 + y * 777);
        png("written-gray16", written(gray16, false));
    }

    // ------------------------------------------------------------------------------------------------ texture packs

    static class RefMinecraft extends Minecraft {
        RefMinecraft() {
            super(0, 0, false);
        }

        public void onCrash(CrashReport report) {
        }
    }

    static String q(String s) {
        if (s == null) {
            return "-";
        }
        StringBuilder sb = new StringBuilder("\"");
        for (char c : s.toCharArray()) {
            if (c == '"' || c == '\\') {
                sb.append('\\').append(c);
            } else if (c < 0x20 || c > 0x7e) {
                sb.append(String.format("\\u%04x", (int) c));
            } else {
                sb.append(c);
            }
        }
        return sb.append('"').toString();
    }

    static byte[] zip(boolean stored, Object... entries) throws Exception {
        ByteArrayOutputStream bo = new ByteArrayOutputStream();
        try (ZipOutputStream z = new ZipOutputStream(bo)) {
            for (int i = 0; i + 1 < entries.length; i += 2) {
                String name = (String) entries[i];
                byte[] data = entries[i + 1] instanceof String ? ((String) entries[i + 1]).getBytes(StandardCharsets.UTF_8) : (byte[]) entries[i + 1];
                ZipEntry e = new ZipEntry(name);
                e.setTime(1262304000000L);
                if (stored) {
                    e.setMethod(ZipEntry.STORED);
                    e.setSize(data.length);
                    e.setCompressedSize(data.length);
                    CRC32 crc = new CRC32();
                    crc.update(data);
                    e.setCrc(crc.getValue());
                }
                z.putNextEntry(e);
                z.write(data);
                z.closeEntry();
            }
        }
        return bo.toByteArray();
    }

    static void file(File dir, String name, byte[] data) throws Exception {
        Files.write(new File(dir, name).toPath(), data);
        out.append("file ").append(name).append(' ').append(Base64.getEncoder().encodeToString(data)).append('\n');
    }

    static Object get(Object o, Class<?> c, String name) throws Exception {
        Field f = c.getDeclaredField(name);
        f.setAccessible(true);
        return f.get(o);
    }

    static void repository() throws Exception {
        File work = Files.createTempDirectory("texture-pack-ref").toFile();
        File packs = new File(work, "texturepacks");
        packs.mkdirs();
        byte[] icon = png(2, 2, 8, 6, b(0, 255, 0, 0, 255, 0, 255, 0, 128, 0, 0, 0, 255, 0, 255, 255, 255, 255, 0));
        byte[] grayIcon = png(2, 1, 8, 0, b(0, 64, 200));
        byte[] terrain = png(1, 1, 8, 2, b(0, 1, 2, 3));
        file(packs, "alpha.zip", zip(false, "pack.txt", "Alpha pack\nSecond line\nThird line is never read", "pack.png", icon,
            "terrain.png", terrain, "gui/items.png", terrain, "textures/blocks/stone.png", terrain, "misc/", new byte[0]));
        file(packs, "Beta Pack.zip", zip(false, "pack.txt", "A first line that is much longer than thirty-four characters\r\nand a second one, also longer than that\r\n"));
        file(packs, "UPPER.ZIP", zip(false, "pack.txt", "Upper case\n"));
        file(packs, "zeta.Zip", zip(false, "pack.txt", "Zeta"));
        file(packs, "cyrillic.zip", zip(false, "pack.txt",
            "Текстуры для PrimeCraft, очень длинное описание\nЭмодзи на границе: 1234567890123456789012345678901\uD83D\uDE00 конец\n"));
        file(packs, "malformed.zip", zip(false, "pack.txt", b('a', 0x80, 'b', 0xe2, 0x82, 'c', 0xc0, 0xaf, 'd', 0xed, 0xa0, 0x80, 'e', 0xf8, 'f', '\n', 'g', 0xf0, 0x9f, 0x98)));
        file(packs, "nodesc.zip", zip(false, "pack.png", grayIcon));
        file(packs, "oneline.zip", zip(false, "pack.txt", "Only one line"));
        file(packs, "empty.zip", zip(false, "pack.txt", ""));
        file(packs, "cr-only.zip", zip(false, "pack.txt", "first\rsecond\r"));
        file(packs, "blank-first.zip", zip(false, "pack.txt", "\nsecond\n"));
        file(packs, "bom.zip", zip(false, "pack.txt", b(0xef, 0xbb, 0xbf, 'B', 'O', 'M', '\n', ' ', 's', 'p', 'a', 'c', 'e', 's', ' ', '\n')));
        file(packs, "stored.zip", zip(true, "pack.txt", "Stored, not deflated\nsecond", "pack.png", icon, "terrain.png", terrain));
        file(packs, "badpng.zip", zip(false, "pack.txt", "Broken icon", "pack.png", b(1, 2, 3)));
        file(packs, "dirpack.zip", zip(false, "pack.txt/", new byte[0], "pack.png/", new byte[0]));
        file(packs, "Pack.TXT.zip", zip(false, "Pack.txt", "wrong case"));
        file(packs, "notazip.zip", b('n', 'o', 't', ' ', 'a', ' ', 'z', 'i', 'p'));
        file(packs, "10.zip", zip(false, "pack.txt", "ten"));
        file(packs, "9.zip", zip(false, "pack.txt", "nine"));
        file(packs, "_under.zip", zip(false, "pack.txt", "under"));
        file(packs, "selected.zip", zip(false, "pack.txt", "The chosen one", "terrain.png", terrain, "gui/gui.png", icon));
        file(packs, "readme.txt", "not a pack".getBytes(StandardCharsets.UTF_8));
        file(packs, "pack.zipx", zip(false, "pack.txt", "zipx"));
        new File(packs, "folder.zip").mkdir();
        out.append("dir folder.zip\n");

        sun.misc.Unsafe u = unsafe();
        Minecraft mc = (Minecraft) u.allocateInstance(RefMinecraft.class);
        Options options = new Options();
        Field optionsFile = Options.class.getDeclaredField("optionsFile");
        optionsFile.setAccessible(true);
        optionsFile.set(options, new File(work, "options.txt"));
        options.skin = "selected.zip";
        mc.options = options;
        TexturePackRepository repo = new TexturePackRepository(mc, work);
        List<TexturePack> all = repo.getAll();
        for (int i = 0; i < all.size(); i++) {
            TexturePack p = all.get(i);
            String idFormat = p.id == null ? "-" : p.id.startsWith(p.name + ":" + new File(packs, p.name).length() + ":") ? "name:length:modified" : q(p.id);
            out.append("pack ").append(i).append(' ').append(p instanceof DefaultTexturePack ? "default" : "file").append(' ')
                .append(q(p.name)).append(' ').append(q(p.desc1)).append(' ').append(q(p.desc2)).append(' ').append(idFormat).append('\n');
            BufferedImage im = (BufferedImage) get(p, p.getClass(), "icon");
            if (p instanceof DefaultTexturePack) {
                out.append("icon ").append(i).append(im == null ? " none" : " default").append('\n');
            } else if (im == null) {
                out.append("icon ").append(i).append(" none\n");
            } else {
                int w = im.getWidth(), h = im.getHeight();
                out.append("icon ").append(i).append(' ').append(w).append(' ').append(h);
                for (int px : im.getRGB(0, 0, w, h, null, 0, w)) out.append(' ').append(String.format("%08x", px));
                out.append('\n');
            }
        }
        out.append("selected ").append(q(repo.selected.name)).append('\n');
        resources(repo.selected);

        String[] picks = {"alpha.zip", "alpha.zip", "Default", "stored.zip", "notazip.zip"};
        for (String name : picks) {
            List<TexturePack> now = repo.getAll();
            int i = 0;
            while (!now.get(i).name.equals(name)) i++;
            boolean changed = repo.selectSkin(now.get(i));
            out.append("select ").append(i).append(' ').append(changed).append(' ').append(q(options.skin)).append('\n');
            out.append("selected ").append(q(repo.selected.name)).append('\n');
            resources(repo.selected);
        }
        repo.selected.deselect();

        for (File f : packs.listFiles()) {
            f.delete();
        }
        packs.delete();
        new File(work, "options.txt").delete();
        work.delete();
    }

    static void resources(TexturePack p) throws Exception {
        for (String path : new String[]{"/terrain.png", "/gui/items.png", "/textures/blocks/stone.png", "/pack.txt", "/pack.png",
                "/misc", "/misc/", "/missing.png", "/gui/gui.png", "/TERRAIN.PNG"}) {
            out.append("replaces ").append(path).append(' ').append(p.replaces(path)).append('\n');
            String own = "-";
            if (p.replaces(path)) {
                try (InputStream in = p.getResource(path)) {
                    own = Base64.getEncoder().encodeToString(in.readAllBytes());
                }
            }
            out.append("resource ").append(path).append(' ').append(own).append('\n');
        }
    }

    static sun.misc.Unsafe unsafe() throws Exception {
        Field f = sun.misc.Unsafe.class.getDeclaredField("theUnsafe");
        f.setAccessible(true);
        return (sun.misc.Unsafe) f.get(null);
    }
}
