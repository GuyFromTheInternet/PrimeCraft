import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.File;
import java.io.PrintStream;
import java.lang.reflect.Field;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.Random;
import java.util.zip.CRC32;
import java.util.zip.Deflater;
import java.util.zip.DeflaterOutputStream;
import java.util.zip.GZIPOutputStream;
import net.minecraft.world.level.storage.RegionFile;

/**
 * Reference data for pc-storage's region file tests (crates/storage/tests/region_parity.rs), from the Java game's own
 * RegionFile on JDK 25. The scratch files go in the directory given as the argument, outside the Java project:
 *
 *   "C:/Program Files/Java/jdk-25/bin/java.exe" -cp D:/Downoloads/MinecraftMod/minecraft/bin \
 *       tools/java-ref/RegionRef.java target/region-ref > crates/storage/tests/data/region_ref.txt
 *
 * ASCII only. Sections:
 *   alloc  - seeded writes of every size class (sector boundaries, the 256-sector limit, rewrites, moves), then the
 *            file reopened and written more: the file checked every 25 writes (CRCs of the offset table and of the
 *            sectors, which chunks have a time, the bytes added)
 *   open   - opening odd files: too short, unaligned, offsets out of range or negative
 *   read   - readChunk on hand-made chunks: null, the exception, or the stream read to its end
 */
public class RegionRef {
    static PrintStream out;
    static Method writeChunk;
    static Field sectorFree;

    public static void main(String[] args) throws Exception {
        out = new PrintStream(new java.io.FileOutputStream(java.io.FileDescriptor.out), false, "US-ASCII");
        File dir = new File(args[0]);
        dir.mkdirs();
        writeChunk = RegionFile.class.getDeclaredMethod("writeChunk", int.class, int.class, byte[].class, int.class);
        writeChunk.setAccessible(true);
        sectorFree = RegionFile.class.getDeclaredField("sectorFree");
        sectorFree.setAccessible(true);
        for (int c = 0; c < 6; c++) {
            alloc(dir, c);
        }
        open(dir);
        read(dir);
        out.flush();
    }

    static String error(Throwable t) {
        if (t instanceof InvocationTargetException) {
            t = t.getCause();
        }
        String m = t.getMessage();
        return t.getClass().getSimpleName() + " " + (m == null ? "-" : m.replace(' ', '_'));
    }

    static String hex(byte[] b) {
        StringBuilder sb = new StringBuilder(b.length * 2);
        for (byte x : b) {
            sb.append(Character.forDigit((x >> 4) & 15, 16)).append(Character.forDigit(x & 15, 16));
        }
        return sb.toString();
    }

    static long crc(byte[] b, int from, int to) {
        CRC32 c = new CRC32();
        c.update(b, from, Math.max(0, to - from));
        return c.getValue();
    }

    // ---------------------------------------------------------------- alloc

    /** The size of the next chunk: the Rust test draws the same. */
    static int size(Random r) {
        int kind = r.nextInt(25);
        if (kind < 8) {
            return r.nextInt(4096 * 3);
        } else if (kind < 13) {
            // Around (size + 5) % 4096 == 0, where the sector count steps.
            return 4096 * (1 + r.nextInt(4)) - 5 + (r.nextInt(3) - 1);
        } else if (kind < 19) {
            return r.nextInt(100000);
        } else if (kind < 20) {
            // Around 255 sectors; from 256 on, b1.7.3 drops the chunk.
            return 4096 * 254 + r.nextInt(4096 * 3);
        } else {
            return r.nextInt(600);
        }
    }

    static void check(String what, int c, int op, File file, RegionFile rf) throws Exception {
        byte[] b = Files.readAllBytes(file.toPath());
        byte[] times = new byte[1024];
        for (int i = 0; i < 1024; i++) {
            int at = 4096 + i * 4;
            times[i] = (byte) ((b[at] | b[at + 1] | b[at + 2] | b[at + 3]) != 0 ? 1 : 0);
        }
        out.println(what + " " + c + " " + op + " " + b.length + " " + crc(b, 0, 4096) + " " + crc(b, 8192, b.length) + " "
            + crc(times, 0, 1024) + " " + rf.takeAddedBytes());
    }

    static void writes(int c, int from, int to, Random r, int range, File file, RegionFile rf) throws Exception {
        for (int op = from; op < to; op++) {
            int x = r.nextInt(range);
            int z = r.nextInt(range);
            int size = size(r);
            byte[] data = new byte[size];
            for (int i = 0; i < size; i++) {
                data[i] = (byte) (op * 31 + i * 7 + c);
            }
            writeChunk.invoke(rf, x, z, data, size);
            if (op % 25 == 24) {
                check("alloc", c, op, file, rf);
            }
        }
    }

    static void alloc(File dir, int c) throws Exception {
        File file = new File(dir, "alloc" + c + ".mcr");
        file.delete();
        Random r = new Random(1000 + c);
        int range = c % 3 == 0 ? 4 : c % 3 == 1 ? 32 : 10;
        RegionFile rf = new RegionFile(file);
        writes(c, 0, 200, r, range, file, rf);
        rf.close();
        rf = new RegionFile(file);
        check("alloc-reopen", c, 200, file, rf);
        writes(c, 200, 300, r, range, file, rf);
        StringBuilder found = new StringBuilder();
        for (int z = 0; z < 32; z++) {
            for (int x = 0; x < 32; x++) {
                found.append(rf.readChunk(x, z) == null ? '0' : '1');
            }
        }
        out.println("alloc-found " + c + " " + crc(found.toString().getBytes("US-ASCII"), 0, 1024));
        rf.close();
        file.delete();
    }

    // ---------------------------------------------------------------- open

    static byte[] filled(int n, int value) {
        byte[] b = new byte[n];
        java.util.Arrays.fill(b, (byte) value);
        return b;
    }

    static void putInt(byte[] b, int at, int v) {
        b[at] = (byte) (v >>> 24);
        b[at + 1] = (byte) (v >>> 16);
        b[at + 2] = (byte) (v >>> 8);
        b[at + 3] = (byte) v;
    }

    static void open(File dir) throws Exception {
        ArrayList<String> names = new ArrayList<>();
        ArrayList<byte[]> files = new ArrayList<>();
        names.add("empty");
        files.add(new byte[0]);
        names.add("short");
        files.add(filled(100, 0x5a));
        names.add("one-sector");
        files.add(filled(4096, 0x11));
        names.add("unaligned-small");
        files.add(filled(5000, 0x22));
        byte[] b = new byte[3 * 4096 + 100];
        putInt(b, 400, 2 << 8 | 1);
        putInt(b, 4, 2 << 8 | 1);
        names.add("unaligned");
        files.add(b);
        b = new byte[4 * 4096];
        putInt(b, 20, 2 << 8 | 1);
        putInt(b, 24, 3 << 8 | 2);
        putInt(b, 28, 1 << 8 | 1);
        putInt(b, 32, 0x00000300);
        putInt(b, 36, 3 << 8 | 1);
        names.add("offsets");
        files.add(b);
        b = new byte[3 * 4096];
        putInt(b, 0, 0xffffff01);
        names.add("negative");
        files.add(b);
        b = new byte[3 * 4096];
        putInt(b, 0, 0x7fffff01);
        names.add("far");
        files.add(b);
        for (int i = 0; i < names.size(); i++) {
            File file = new File(dir, "open-" + names.get(i) + ".mcr");
            if (i == 0) {
                file.delete();
            } else {
                Files.write(file.toPath(), files.get(i));
            }
            String outcome;
            try {
                RegionFile rf = new RegionFile(file);
                @SuppressWarnings("unchecked")
                ArrayList<Boolean> free = (ArrayList<Boolean>) sectorFree.get(rf);
                StringBuilder sb = new StringBuilder();
                for (Boolean f : free) {
                    sb.append(f ? '1' : '0');
                }
                rf.close();
                byte[] after = Files.readAllBytes(file.toPath());
                outcome = "ok " + after.length + " " + crc(after, 0, after.length) + " " + sb + " " + rf.takeAddedBytes();
            } catch (Throwable e) {
                byte[] after = Files.readAllBytes(file.toPath());
                outcome = "err " + error(e) + " " + after.length + " " + crc(after, 0, after.length);
            }
            out.println("open " + names.get(i) + " " + outcome);
            file.delete();
        }
    }

    // ---------------------------------------------------------------- read

    static byte[] zlib(byte[] data) throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        DeflaterOutputStream d = new DeflaterOutputStream(bos);
        d.write(data);
        d.close();
        return bos.toByteArray();
    }

    static byte[] gzip(byte[] data) throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        GZIPOutputStream g = new GZIPOutputStream(bos);
        g.write(data);
        g.close();
        return bos.toByteArray();
    }

    /** A chunk at sector `sector`: length, version, data. */
    static void chunk(byte[] file, int index, int sector, int sectors, int length, int version, byte[] data) {
        putInt(file, index * 4, sector << 8 | sectors);
        putInt(file, sector * 4096, length);
        file[sector * 4096 + 4] = (byte) version;
        System.arraycopy(data, 0, file, sector * 4096 + 5, Math.min(data.length, file.length - sector * 4096 - 5));
    }

    static void read(File dir) throws Exception {
        byte[] text = new byte[3000];
        for (int i = 0; i < text.length; i++) {
            text[i] = (byte) ("The quick brown fox ".charAt(i % 20) + i / 20 % 3);
        }
        byte[] z = zlib(text);
        byte[] g = gzip(text);
        out.println("read-data " + hex(z) + " " + hex(g));
        byte[] f = new byte[22 * 4096];
        chunk(f, 0, 2, 1, z.length + 1, 2, z);
        chunk(f, 1, 3, 1, g.length + 1, 1, g);
        chunk(f, 2, 4, 1, z.length + 1, 3, z);
        chunk(f, 3, 5, 1, 4097, 2, z);
        chunk(f, 4, 6, 1, 0, 2, z);
        chunk(f, 5, 7, 1, 1, 2, z);
        putInt(f, 6 * 4, 40 << 8 | 1);
        // Sector -1 with a count of 0: the constructor marks nothing, readChunk seeks to -4096 and fails.
        putInt(f, 7 * 4, 0xffffff00);
        chunk(f, 8, 8, 1, z.length + 200, 2, z);
        byte[] bad = z.clone();
        bad[5] ^= 0x40;
        chunk(f, 9, 9, 1, bad.length + 1, 2, bad);
        chunk(f, 10, 10, 1, Integer.MIN_VALUE, 2, z);
        chunk(f, 11, 11, 1, -5, 2, z);
        byte[] badHeader = g.clone();
        badHeader[0] = 0x1e;
        chunk(f, 12, 12, 1, badHeader.length + 1, 1, badHeader);
        chunk(f, 13, 13, 1, 1, 1, g);
        chunk(f, 14, 14, 1, 6, 1, g);
        byte[] badTrailer = g.clone();
        badTrailer[badTrailer.length - 3] ^= 1;
        chunk(f, 15, 15, 1, badTrailer.length + 1, 1, badTrailer);
        chunk(f, 16, 16, 1, z.length / 2, 2, z);
        chunk(f, 17, 17, 2, 4096 * 2, 2, z);
        // The last sector, and a length of a whole sector: the data runs 4 bytes past the end of the file, which
        // read() leaves zero.
        chunk(f, 18, 21, 1, 4096, 2, z);
        chunk(f, 19, 20, 1, z.length + 1, 0, z);
        // An offset of 0 sectors.
        putInt(f, 20 * 4, 19 << 8);
        putInt(f, 19 * 4096, z.length + 1);
        f[19 * 4096 + 4] = 2;
        File file = new File(dir, "read.mcr");
        Files.write(file.toPath(), f);
        out.println("read-file " + f.length + " " + crc(f, 0, f.length));
        RegionFile rf = new RegionFile(file);
        for (int i = 0; i <= 20; i++) {
            String outcome;
            try {
                DataInputStream in = rf.readChunk(i, 0);
                if (in == null) {
                    outcome = "null";
                } else {
                    ByteArrayOutputStream bo = new ByteArrayOutputStream();
                    byte[] buf = new byte[4096];
                    String end = "-";
                    try {
                        int n;
                        while ((n = in.read(buf)) > 0) {
                            bo.write(buf, 0, n);
                        }
                    } catch (Throwable e) {
                        end = error(e);
                    }
                    byte[] all = bo.toByteArray();
                    outcome = "stream " + (end.equals("-") ? all.length + " " + crc(all, 0, all.length) : "- -") + " " + end;
                }
            } catch (Throwable e) {
                outcome = "err " + error(e);
            }
            out.println("read " + i + " " + outcome);
        }
        rf.close();
        file.delete();
    }
}
