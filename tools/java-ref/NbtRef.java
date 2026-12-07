import com.mojang.nbt.ByteArrayTag;
import com.mojang.nbt.ByteTag;
import com.mojang.nbt.CompoundTag;
import com.mojang.nbt.DoubleTag;
import com.mojang.nbt.EndTag;
import com.mojang.nbt.FloatTag;
import com.mojang.nbt.IntTag;
import com.mojang.nbt.ListTag;
import com.mojang.nbt.LongTag;
import com.mojang.nbt.NbtIo;
import com.mojang.nbt.ShortTag;
import com.mojang.nbt.StringTag;
import com.mojang.nbt.Tag;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.PrintStream;
import java.util.ArrayList;
import java.util.List;
import java.util.Random;
import java.util.zip.CRC32;
import java.util.zip.GZIPOutputStream;
import net.minecraft.client.harness.Snbt;

/**
 * Reference data for pc-nbt's parity tests (crates/nbt/tests/java_parity.rs), from the Java game's own NBT classes and
 * the harness's Snbt, run on JDK 25:
 *
 *   "C:/Program Files/Java/jdk-25/bin/java.exe" -Xmx1g -cp D:/Downoloads/MinecraftMod/minecraft/bin \
 *       tools/java-ref/NbtRef.java > crates/nbt/tests/data/nbt_ref.txt.new
 *   gzip -9 -n -c crates/nbt/tests/data/nbt_ref.txt.new > crates/nbt/tests/data/nbt_ref.txt.gz && rm crates/nbt/tests/data/nbt_ref.txt.new
 *
 * ASCII only (Java 17 reads sources in the platform charset); text the tests compare is printed with every character
 * outside printable ASCII as a backslash-u escape. Lines are "<key> <fields...>", fields separated by single spaces.
 *
 * Sections:
 *   order   - CompoundTag iteration order after seeded sequences of puts and removes (java.util.HashMap's order)
 *   nbt     - NbtIo.write of hand-built compounds, as hex, and Snbt.write of them
 *   read    - NbtIo.read of hand-made and mutated inputs: the bytes written back, or the exception
 *   gzip    - NbtIo.readCompressed of Java's own gzip and damaged copies of it
 *   snbt    - Snbt.parse of awkward text: Snbt.write of the result and its bytes, or the error
 *   merge, path, matches - the harness's NBT edits
 *   f2s, d2s - Float.toString and Double.toString (used by Snbt.write), and parse - Float/Double.parseFloat
 */
public class NbtRef {
    static PrintStream out;

    public static void main(String[] args) throws Exception {
        out = new PrintStream(new java.io.FileOutputStream(java.io.FileDescriptor.out), false, "US-ASCII");
        order();
        nbt();
        read();
        gzip();
        snbt();
        merge();
        path();
        matches();
        numbers();
        out.flush();
    }

    // ---------------------------------------------------------------- helpers

    static String hex(byte[] b) {
        StringBuilder sb = new StringBuilder(b.length * 2);
        for (byte x : b) {
            sb.append(Character.forDigit((x >> 4) & 15, 16)).append(Character.forDigit(x & 15, 16));
        }
        return sb.length() == 0 ? "-" : sb.toString();
    }

    static byte[] unhex(String s) {
        s = s.replace(" ", "");
        byte[] b = new byte[s.length() / 2];
        for (int i = 0; i < b.length; i++) {
            b[i] = (byte) Integer.parseInt(s.substring(i * 2, i * 2 + 2), 16);
        }
        return b;
    }

    /** Printable ASCII stays; everything else, and backslash and space, becomes a backslash-u escape. */
    static String esc(String s) {
        if (s == null) {
            return "\\null";
        }
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (c > 32 && c < 127 && c != '\\') {
                sb.append(c);
            } else {
                sb.append(String.format("\\u%04x", (int) c));
            }
        }
        return sb.length() == 0 ? "\\e" : sb.toString();
    }

    static byte[] write(CompoundTag tag) throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        NbtIo.write(tag, new DataOutputStream(bos));
        return bos.toByteArray();
    }

    static byte[] writeNamed(Tag tag) throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        Tag.writeNamedTag(tag, new DataOutputStream(bos));
        return bos.toByteArray();
    }

    static String error(Throwable t) {
        return t.getClass().getSimpleName() + " " + esc(t.getMessage());
    }

    // ---------------------------------------------------------------- order

    static final String ALNUM = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_";
    static final String[] UNI = {"a", "\u044f", "\u4e2d", "\ud83d\ude00", "\u0000", "\u00e9", "Z", "\uffff", "7"};

    static String key(Random r, int gen) {
        switch (gen) {
            case 0: {
                int len = 1 + r.nextInt(12);
                char[] c = new char[len];
                for (int i = 0; i < len; i++) {
                    c[i] = ALNUM.charAt(r.nextInt(ALNUM.length()));
                }
                return new String(c);
            }
            case 1: {
                int len = 1 + r.nextInt(3);
                char[] c = new char[len];
                for (int i = 0; i < len; i++) {
                    c[i] = (char) ('a' + r.nextInt(6));
                }
                return new String(c);
            }
            case 2: {
                if (r.nextBoolean()) {
                    return key(r, 0);
                }
                int n = 2 + r.nextInt(5);
                StringBuilder sb = new StringBuilder();
                for (int i = 0; i < n; i++) {
                    sb.append(r.nextBoolean() ? "Aa" : "BB");
                }
                return sb.toString();
            }
            case 3: {
                int len = 1 + r.nextInt(6);
                StringBuilder sb = new StringBuilder();
                for (int i = 0; i < len; i++) {
                    sb.append(UNI[r.nextInt(UNI.length)]);
                }
                return sb.toString();
            }
            default: {
                // Different hashes, same low six bits: one bucket until the table passes 64, then split.
                while (true) {
                    String k = key(r, 0);
                    int h = k.hashCode();
                    if (((h ^ (h >>> 16)) & 63) == 0) {
                        return k;
                    }
                }
            }
        }
    }

    static void order() {
        int[][] shapes = {
            // pool size bound, ops bound, remove percent
            {12, 20, 0}, {30, 60, 0}, {30, 60, 20}, {200, 400, 0}, {200, 400, 10}, {2000, 4000, 0}, {2000, 4000, 30},
            {3000, 6000, 45},
        };
        int caseNo = 0;
        for (int gen = 0; gen < 5; gen++) {
            for (int[] shape : shapes) {
                for (int rep = 0; rep < 3; rep++) {
                    long seed = 1000L * gen + 10L * caseNo + rep;
                    caseNo++;
                    Random r = new Random(seed);
                    int poolSize = 1 + r.nextInt(gen == 4 ? Math.min(shape[0], 400) : shape[0]);
                    String[] pool = new String[poolSize];
                    for (int i = 0; i < poolSize; i++) {
                        pool[i] = key(r, gen);
                    }
                    CompoundTag t = new CompoundTag();
                    int ops = 1 + r.nextInt(shape[1]);
                    StringBuilder checks = new StringBuilder();
                    for (int op = 0; op < ops; op++) {
                        int k = r.nextInt(poolSize);
                        if (r.nextInt(100) < shape[2]) {
                            t.remove(pool[k]);
                        } else {
                            t.putInt(pool[k], op);
                        }
                        if (op % 97 == 96) {
                            checks.append(' ').append(orderHash(t, pool));
                        }
                    }
                    out.println("order " + seed + " " + gen + " " + shape[0] + " " + shape[1] + " " + shape[2] + checks);
                    StringBuilder sb = new StringBuilder("order-keys " + seed);
                    for (Tag tag : t.getAllTags()) {
                        sb.append(' ').append(indexOf(pool, tag.getName()));
                    }
                    out.println(sb);
                }
            }
        }
    }

    static int indexOf(String[] pool, String k) {
        for (int i = 0; i < pool.length; i++) {
            if (pool[i].equals(k)) {
                return i;
            }
        }
        return -1;
    }

    static int orderHash(CompoundTag t, String[] pool) {
        int h = 0;
        for (Tag tag : t.getAllTags()) {
            h = h * 31 + indexOf(pool, tag.getName());
        }
        return h;
    }

    // ---------------------------------------------------------------- nbt

    static ListTag<Tag> list(Tag... tags) {
        ListTag<Tag> l = new ListTag<>();
        for (Tag t : tags) {
            l.add(t);
        }
        return l;
    }

    static String repeat(String s, int n) {
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < n; i++) {
            sb.append(s);
        }
        return sb.toString();
    }

    /** The compounds built here are built the same way in the Rust test, case by case. */
    static CompoundTag build(int which) {
        CompoundTag c = new CompoundTag();
        switch (which) {
            case 0:
                break;
            case 1:
                c.putByte("byte", (byte) -128);
                c.putShort("short", (short) -32768);
                c.putInt("int", Integer.MIN_VALUE);
                c.putLong("long", Long.MIN_VALUE);
                c.putFloat("float", -0.0F);
                c.putDouble("double", Double.MIN_VALUE);
                c.putString("string", "");
                c.putByteArray("bytes", new byte[] {0, 1, 127, -128, -1});
                c.putBoolean("bool", true);
                c.putCompound("empty", new CompoundTag());
                c.put("list", new ListTag<Tag>());
                break;
            case 2:
                c.putFloat("nan", Float.intBitsToFloat(0x7fc00001));
                c.putFloat("inf", Float.NEGATIVE_INFINITY);
                c.putFloat("min", Float.MIN_VALUE);
                c.putFloat("max", Float.MAX_VALUE);
                c.putDouble("dnan", Double.longBitsToDouble(0x7ff8000000000123L));
                c.putDouble("dinf", Double.POSITIVE_INFINITY);
                c.putDouble("e7", 1.0E7);
                c.putDouble("e7m", 9999999.999999998);
                c.putDouble("e-3", 0.001);
                c.putDouble("e-3m", 9.999999999999998E-4);
                c.putFloat("f7", 1.0E7F);
                c.putFloat("f-3", 0.001F);
                c.putDouble("third", 1.0 / 3.0);
                c.putFloat("tenth", 0.1F);
                c.putDouble("d2e-323", 2 * Double.MIN_VALUE);
                c.putFloat("f3e-45", 3 * Float.MIN_VALUE);
                c.putDouble("big", 1.0E23);
                c.putDouble("neg", -123456.789);
                break;
            case 3:
                c.putString("nul", "a\u0000b");
                c.putString("ru", "\u041f\u0440\u0438\u0432\u0435\u0442, \u043c\u0438\u0440");
                c.putString("emoji", "\ud83d\ude00!");
                c.putString("quote", "say \"hi\" \\ back");
                c.putString("\u043a\u043b\u044e\u0447", "key in Russian");
                c.putString("with space", "x");
                c.putString("a.b-c+d_e", "bare key");
                c.putString("", "empty key");
                c.putString("max", repeat("a", 65535));
                c.putString("max3", repeat("\u20ac", 21845));
                break;
            case 4:
                c.put("ends", list(new EndTag(), new EndTag(), new EndTag()));
                c.put("bytes", list(new ByteTag((byte) 1), new ByteTag((byte) -1)));
                c.put("shorts", list(new ShortTag((short) 300)));
                c.put("ints", list(new IntTag(1), new IntTag(2), new IntTag(3)));
                c.put("longs", list(new LongTag(1L << 40)));
                c.put("floats", list(new FloatTag(0.5F), new FloatTag(-2.0F)));
                c.put("doubles", list(new DoubleTag(1.0), new DoubleTag(2.5), new DoubleTag(-0.0)));
                c.put("arrays", list(new ByteArrayTag(new byte[0]), new ByteArrayTag(new byte[] {9})));
                c.put("strings", list(new StringTag("x"), new StringTag("")));
                c.put("lists", list(list(), list(new IntTag(7)), list(list(new StringTag("deep")))));
                CompoundTag inner = new CompoundTag();
                inner.putShort("id", (short) 3);
                inner.putByte("Count", (byte) 64);
                c.put("compounds", list(inner, new CompoundTag()));
                break;
            case 5: {
                CompoundTag cur = c;
                for (int i = 0; i < 40; i++) {
                    CompoundTag next = new CompoundTag();
                    next.putInt("depth", i);
                    cur.putCompound("c" + (i % 3), next);
                    cur = next;
                }
                break;
            }
            case 6:
                // An entity much as b1.7.3 saves a dropped item.
                c.putString("id", "Item");
                c.put("Pos", list(new DoubleTag(12.5), new DoubleTag(64.0), new DoubleTag(-3.25)));
                c.put("Motion", list(new DoubleTag(Double.MIN_VALUE), new DoubleTag(0.0), new DoubleTag(-Double.MIN_VALUE)));
                c.put("Rotation", list(new FloatTag(90.0F), new FloatTag(0.0F)));
                c.putFloat("FallDistance", 0.0F);
                c.putShort("Fire", (short) -1);
                c.putShort("Air", (short) 300);
                c.putBoolean("OnGround", true);
                c.putShort("Health", (short) 5);
                c.putShort("Age", (short) 1234);
                CompoundTag item = new CompoundTag();
                item.putShort("id", (short) 4);
                item.putByte("Count", (byte) 1);
                item.putShort("Damage", (short) 0);
                c.putCompound("Item", item);
                break;
            case 7:
                // Puts that overwrite, and a remove, on the way.
                for (int i = 0; i < 30; i++) {
                    c.putInt("k" + i, i);
                }
                c.putString("k3", "again");
                c.remove("k7");
                c.remove("missing");
                c.putLong("k7", 7L);
                break;
            default:
                throw new IllegalArgumentException();
        }
        return c;
    }

    static void nbt() throws Exception {
        for (int i = 0; i <= 7; i++) {
            CompoundTag c = build(i);
            out.println("nbt " + i + " " + hex(write(c)));
            out.println("nbt-snbt " + i + " " + esc(Snbt.write(c)));
        }
        CompoundTag named = build(6);
        named.setName("Root name");
        out.println("nbt-named " + hex(write(named)));
        CompoundTag tooLong = new CompoundTag();
        tooLong.putString("s", repeat("\u044f", 32768));
        try {
            write(tooLong);
            out.println("nbt-toolong ok");
        } catch (Exception e) {
            out.println("nbt-toolong " + error(e));
        }
    }

    // ---------------------------------------------------------------- read

    static final String[] READ_CASES = {
        "",
        "00",
        "0a",
        "0a00",
        "0a0000",
        "0a000000",
        "0a00000000ffee",
        "0100016105",
        "0a00016100",
        "08000161000178",
        "0a0000 0b 0001 61 00",
        "0a0000 0b 0001",
        "0a0000 ff 0001 61 00",
        "0a0000 09 0001 61 0b 00000001 00",
        "0a0000 09 0001 61 0b 00000000 00",
        "0a0000 09 0001 61 ff 00000000 00",
        "0a0000 09 0001 61 0a 00000000 00",
        "0a0000 09 0001 61 03 ffffffff 00",
        "0a0000 09 0001 61 03 80000000 00",
        "0a0000 09 0001 61 00 00000003 00",
        "0a0000 09 0001 61 00 7fffffff 00",
        "0a0000 09 0001 61 01 00000002 7f80 00",
        "0a0000 09 0001 61 03 00000002 0000000100000002 00",
        "0a0000 09 0001 61 03 00000003 0000000100000002 00",
        "0a0000 09 0001 61 08 00000002 0001 78 0000 00",
        "0a0000 09 0001 61 09 00000002 01 00000000 03 00000001 00000005 00",
        "0a0000 09 0001 61 0a 00000002 0300016200000001 00 00 00",
        "0a0000 09 0001 61 0a 00000002 00",
        "0a0000 07 0001 61 ffffffff 00",
        "0a0000 07 0001 61 80000000 00",
        "0a0000 07 0001 61 00000003 010203 00",
        "0a0000 07 0001 61 00000004 010203",
        "0a0000 07 0001 61 00100000 00",
        "0a0000 08 0001 61 0002 c080 00",
        "0a0000 08 0001 61 0001 00 00",
        "0a0000 08 0001 61 0002 c0af 00",
        "0a0000 08 0001 61 0003 e08080 00",
        "0a0000 08 0001 61 0001 80 00",
        "0a0000 08 0001 61 0001 c3 00",
        "0a0000 08 0001 61 0002 c341 00",
        "0a0000 08 0001 61 0003 e282 41 00",
        "0a0000 08 0001 61 0004 f09f9880 00",
        "0a0000 08 0001 61 0006 eda0bdedb880 00",
        "0a0000 08 0001 61 0005 d18fe282ac 00",
        "0a0000 08 0001 61 0005 d18fe282",
        "0a0000 08 0001 61 ffff 00",
        "0a0000 08 0002 c080 0001 78 00",
        "0a0000 03 0001 61 00000001 03 0001 61 00000002 00",
        "0a0000 03 0001 61 00000001 08 0001 61 0001 78 00",
        "0a0000 03 0001 61 00000001 00 03 0001 62 00000002 00",
        "0a0003 616263 0a 0001 78 0a 0000 00 00 00",
        "0a0000 0a 0001 78 0a 0000 00 00",
        "0a0000 04 0001 6c 0102030405060708 05 0001 66 7fc00001 06 0001 64 7ff8000000000123 00",
        "0a0000 02 0001 73 8000 01 0001 62 80 00",
    };

    static String readOutcome(byte[] in) {
        try {
            CompoundTag t = NbtIo.read(new DataInputStream(new ByteArrayInputStream(in)));
            byte[] w = write(t);
            CRC32 crc = new CRC32();
            crc.update(w);
            return "ok " + (hasLoneSurrogate(t) ? "lone " : "") + w.length + " " + crc.getValue() + " " + (w.length <= 64 ? hex(w) : "-");
        } catch (Throwable e) {
            return "err " + error(e);
        }
    }

    static boolean hasLoneSurrogate(Tag t) {
        if (t instanceof StringTag) {
            return lone(((StringTag) t).data) || lone(t.getName());
        }
        if (t instanceof CompoundTag) {
            for (Tag c : ((CompoundTag) t).getAllTags()) {
                if (lone(c.getName()) || hasLoneSurrogate(c)) {
                    return true;
                }
            }
        }
        if (t instanceof ListTag) {
            ListTag<?> l = (ListTag<?>) t;
            for (int i = 0; i < l.size(); i++) {
                if (hasLoneSurrogate(l.get(i))) {
                    return true;
                }
            }
        }
        return false;
    }

    static boolean lone(String s) {
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (Character.isHighSurrogate(c)) {
                if (i + 1 < s.length() && Character.isLowSurrogate(s.charAt(i + 1))) {
                    i++;
                } else {
                    return true;
                }
            } else if (Character.isLowSurrogate(c)) {
                return true;
            }
        }
        return false;
    }

    static void read() throws Exception {
        for (int i = 0; i < READ_CASES.length; i++) {
            out.println("read " + i + " " + hex(unhex(READ_CASES[i])) + " " + readOutcome(unhex(READ_CASES[i])));
        }
        // Mutations of a realistic compound. The Rust test makes the same mutations from the same seeds.
        CompoundTag base = build(6);
        base.put("Inventory", list(build(4), build(1)));
        byte[] bytes = write(base);
        out.println("mutate-base " + hex(bytes));
        for (int seed = 0; seed < 4000; seed++) {
            byte[] m = mutate(bytes, new Random(seed));
            out.println("mutate " + seed + " " + readOutcome(m));
        }
    }

    static byte[] mutate(byte[] in, Random r) {
        List<Byte> b = new ArrayList<>();
        for (byte x : in) {
            b.add(x);
        }
        int n = 1 + r.nextInt(4);
        for (int i = 0; i < n; i++) {
            int kind = r.nextInt(4);
            if (b.isEmpty()) {
                break;
            }
            int at = r.nextInt(b.size());
            switch (kind) {
                case 0:
                    b.set(at, (byte) r.nextInt(256));
                    break;
                case 1:
                    while (b.size() > at) {
                        b.remove(b.size() - 1);
                    }
                    break;
                case 2:
                    b.add(at, (byte) r.nextInt(256));
                    break;
                default:
                    b.remove(at);
                    break;
            }
        }
        byte[] out = new byte[b.size()];
        for (int i = 0; i < out.length; i++) {
            out[i] = b.get(i);
        }
        return out;
    }

    // ---------------------------------------------------------------- gzip

    static byte[] gz(byte[] data) throws Exception {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        GZIPOutputStream g = new GZIPOutputStream(bos);
        g.write(data);
        g.close();
        return bos.toByteArray();
    }

    static String gzipOutcome(byte[] in) {
        try {
            CompoundTag t = NbtIo.readCompressed(new ByteArrayInputStream(in));
            byte[] w = write(t);
            CRC32 crc = new CRC32();
            crc.update(w);
            return "ok " + w.length + " " + crc.getValue();
        } catch (Throwable e) {
            return "err " + error(e);
        }
    }

    static void gzip() throws Exception {
        byte[] data = write(build(6));
        byte[] z = gz(data);
        List<byte[]> cases = new ArrayList<>();
        cases.add(z);
        byte[] c;
        c = z.clone();
        c[c.length - 6] ^= 0x55; // trailer CRC
        cases.add(c);
        cases.add(java.util.Arrays.copyOf(z, z.length - 8)); // no trailer
        cases.add(java.util.Arrays.copyOf(z, z.length - 3)); // half a trailer
        cases.add(java.util.Arrays.copyOf(z, z.length / 2)); // half the data
        c = z.clone();
        c[0] = 0x1e;
        cases.add(c); // not gzip
        c = z.clone();
        c[2] = 7;
        cases.add(c); // not deflate
        c = java.util.Arrays.copyOf(z, z.length + 5);
        cases.add(c); // trailing zeros
        byte[] a = gz(java.util.Arrays.copyOf(data, 40));
        byte[] b = gz(java.util.Arrays.copyOfRange(data, 40, data.length));
        c = new byte[a.length + b.length];
        System.arraycopy(a, 0, c, 0, a.length);
        System.arraycopy(b, 0, c, a.length, b.length);
        cases.add(c); // two members, the tag spanning them
        c = c.clone();
        c[a.length - 6] ^= 0x55;
        cases.add(c); // two members, the first one's trailer bad
        c = z.clone();
        c[12] ^= 0x40;
        cases.add(c); // damaged deflate data
        c = new byte[z.length + 12];
        System.arraycopy(z, 0, c, 0, 3);
        c[3] = 8 | 16 | 2; // FNAME, FCOMMENT, FHCRC
        System.arraycopy(z, 4, c, 4, 6);
        c[10] = 'n';
        c[11] = 0;
        c[12] = 'c';
        c[13] = 0;
        CRC32 hcrc = new CRC32();
        hcrc.update(c, 0, 14);
        c[14] = (byte) hcrc.getValue();
        c[15] = (byte) (hcrc.getValue() >> 8);
        System.arraycopy(z, 10, c, 16, z.length - 10);
        cases.add(java.util.Arrays.copyOf(c, z.length + 6)); // a header with a name, a comment and its CRC
        c = c.clone();
        c[14] ^= 1;
        cases.add(java.util.Arrays.copyOf(c, z.length + 6)); // the same with a bad header CRC
        for (int i = 0; i < cases.size(); i++) {
            out.println("gzip " + i + " " + hex(cases.get(i)) + " " + gzipOutcome(cases.get(i)));
        }
    }

    // ---------------------------------------------------------------- snbt

    static final String[] SNBT_CASES = {
        "{}", " { } ", "{a:1}", "{a:1b,b:2s,c:3,d:4L,e:5.0f,f:6.0d,g:7.5}", "{A:1B,B:2S,C:4l,D:5F,E:6D}",
        "{a:300b}", "{a:-129b}", "{a:70000s}", "{a:2147483647}", "{a:2147483648}", "{a:-2147483649}",
        "{a:9223372036854775807}", "{a:9223372036854775808}", "{a:1.5b}", "{a:1e5}", "{a:1E5f}", "{a:1e5b}",
        "{a:.5}", "{a:5.}", "{a:+5}", "{a:-0}", "{a:-0.0}", "{a:-0.0f}", "{a:+.5e-3d}", "{a:1e400}", "{a:1e-400}",
        "{a:1e39f}", "{a:1e-46f}", "{a:7e-46f}", "{a:3.4028235e38f}", "{a:3.4028236e38f}", "{a:0.1f}",
        "{a:2.4703282292062328e-324}", "{a:4.9e-324}", "{a:123456789012345678901234567890}",
        "{a:NaN}", "{a:NaNd}", "{a:Infinity}", "{a:-Infinity}", "{a:true}", "{a:FALSE}", "{a:TrUe}",
        "{a:fal\u017fe}", "{a:tru}", "{a:0x10}", "{a:1_000}", "{a:12abc}", "{a:-}", "{a:+}", "{a:.}",
        "{a:\"str\"}", "{a:'str'}", "{a:\"it's\"}", "{a:'say \"hi\"'}", "{a:\"back\\\\slash\"}", "{a:\"q\\\"q\"}",
        "{a:\"\\n\"}", "{a:\"unterminated}", "{\"quoted key\":1}", "{'k':1}", "{\"\":1}", "{:1}", "{a}", "{a:}",
        "{a:1,}", "{a:1 b:2}", "{a:1,b:2,a:3}", "{a:[]}", "{a:[1,2,3]}", "{a:[1b,2b]}", "{a:[1,2b]}",
        "{a:[[1],[2,3],[]]}", "{a:[{x:1},{y:2}]}", "{a:[B;]}", "{a:[B;1b,2,-3B]}", "{a:[B; 1 , 2 ]}",
        "{a:[B;300]}", "{a:[B;1.5]}", "{a:[B;x]}", "{a:[B;1b,]}", "{a:[ B;1]}", "{a:[\"x\",'y']}",
        "{a:[1,]}", "{a:[,]}", "{a:[1 2]}", "{a:{b:{c:{d:1}}}}", "{\u043a\u043b\u044e\u0447:\u0437\u043d\u0430\u0447}",
        "{a:\u0661\u0662}", "{a:\u0967}", "{a:x\u00b2}", "{\u00bd:1}", "{a:\u2160}", "{a:\u00aa}",
        "{a:\ud835\udd38}", "{a:'\ud83d\ude00'}", "\t{\u000ba\u001c:\u2003 1 \u3000}\n", "{a:\u00a01}",
        "{a:1}x", "{a:1} ", "[1,2]", "5", "\"s\"", "", "   ", "{", "}", "{a:1", "{a:[1", "{a:{", "{a:\"x\\",
        "{a.b:1}", "{a+b:1}", "{-1:2}", "{1e5:2}", "{a:b c}", "{a:\u00e9t\u00e9}", "{a:\u0000}",
        "{a:-1L,b:-1s,c:-1b,d:-1.25f,e:-1.25d,f:1.0e10,g:12345678.9f,h:0.001f,i:0.0001}",
        "{a:1.0E-5f,b:9999999.0,c:10000000.0,d:1.0E7f,e:100000.0f}",
    };

    static void snbt() throws Exception {
        for (int i = 0; i < SNBT_CASES.length; i++) {
            String s = SNBT_CASES[i];
            String outcome;
            try {
                Tag t = Snbt.parse(s);
                outcome = "ok " + esc(Snbt.write(t)) + " " + hex(writeNamed(t));
            } catch (Throwable e) {
                outcome = "err " + error(e);
            }
            out.println("snbt " + i + " " + esc(s) + " " + outcome);
            String compound;
            try {
                compound = "ok " + esc(Snbt.write(Snbt.parseCompound(s)));
            } catch (Throwable e) {
                compound = "err " + error(e);
            }
            out.println("snbt-compound " + i + " " + compound);
        }
    }

    // ---------------------------------------------------------------- merge, path, matches

    static final String[][] MERGE_CASES = {
        {"{Health:20s,Pos:[1.0d,2.0d,3.0d]}", "{Health:5,Pos:[4,5,6]}"},
        {"{a:1b}", "{a:2.7}"},
        {"{a:1.5f}", "{a:2L}"},
        {"{a:100L}", "{a:1e20}"},
        {"{a:1}", "{a:\"x\"}"},
        {"{a:\"x\"}", "{a:5}"},
        {"{a:{b:1s,c:2}}", "{a:{b:9,d:4}}"},
        {"{a:{b:1}}", "{a:5}"},
        {"{a:5}", "{a:{b:1}}"},
        {"{a:[1b,2b]}", "{a:[3,4,5]}"},
        {"{a:[]}", "{a:[3,4]}"},
        {"{a:[\"s\"]}", "{a:[3]}"},
        {"{a:[{x:1}]}", "{a:[{y:2}]}"},
        {"{a:[1.0f]}", "{a:[2,3]}"},
        {"{a:[1L]}", "{a:[]}"},
        {"{}", "{z:1,y:2,x:3,w:4,v:5,u:6,t:7,s:8,r:9,q:10,p:11,o:12,n:13,m:14,l:15,k:16,j:17}"},
        {"{a:1,b:2,c:3,d:4,e:5,f:6,g:7,h:8,i:9,j:10,k:11,l:12}", "{m:13,n:14,o:15,AaAa:1,BBBB:2,AaBB:3,BBAa:4}"},
        {"{Motion:[0.0d,0.0d,0.0d]}", "{Motion:[1,2.5,-3]}"},
        {"{a:1s}", "{a:2147483647}"},
        {"{a:1b}", "{a:-1e30}"},
    };

    static void merge() throws Exception {
        for (int i = 0; i < MERGE_CASES.length; i++) {
            String outcome;
            try {
                CompoundTag target = Snbt.parseCompound(MERGE_CASES[i][0]);
                Snbt.merge(target, Snbt.parseCompound(MERGE_CASES[i][1]));
                outcome = "ok " + esc(Snbt.write(target)) + " " + hex(write(target));
            } catch (Throwable e) {
                outcome = "err " + error(e);
            }
            out.println("merge " + i + " " + outcome);
        }
    }

    static final String PATH_ROOT = "{Items:[{id:3s,Count:5b,tag:{x:1}},{id:4s}],Pos:[1.0d,2.0d,3.0d],a:{b:{c:7}},s:\"str\",'odd key':1,e:[]}";
    static final String[] PATHS = {
        "", "Items", "Items[0]", "Items[0].id", "Items[1].id", "Items[2]", "Items[-1]", "Items[ 1 ]", "Items[1",
        "Items[x]", "Items[]", "Pos[2]", "a.b.c", "a..b", ".a", "a.b.c.d", "a.x", "s[0]", "s.x", "e[0]", "Pos[0].x",
        "odd key", "Items[0]tag", "Items[0].tag.x", "Items[+1]", "Items[\u0661]", "a[0]", "[0]", "Items[0][0]",
        "Items[99999999999]",
    };

    static void path() throws Exception {
        CompoundTag root = Snbt.parseCompound(PATH_ROOT);
        for (int i = 0; i < PATHS.length; i++) {
            String outcome;
            try {
                Tag t = Snbt.path(root, PATHS[i]);
                outcome = t == null ? "null" : "ok " + esc(Snbt.write(t));
            } catch (Throwable e) {
                outcome = "err " + error(e);
            }
            out.println("path " + i + " " + esc(PATHS[i]) + " " + outcome);
        }
    }

    static final String[][] MATCHES = {
        {"s", "str"}, {"s", "\"str\""}, {"s", "'str'"}, {"s", "\"str'"}, {"s", "\""}, {"s", "STR"},
        {"Items[0].id", "3"}, {"Items[0].id", "3s"}, {"Items[0].id", "3.0000001"}, {"Items[0].id", "3.00001"},
        {"Items[0].id", "x"}, {"Items[0].id", "{"}, {"Pos[1]", "2"}, {"Pos", "[1.0d,2.0d,3.0d]"}, {"Pos", "[1,2,3]"},
        {"a", "{b:{c:7}}"}, {"a", "{b:{c:7b}}"}, {"a", "{"}, {"e", "[]"}, {"Items[1]", "{id:4s}"},
        {"Items[0].Count", "5"}, {"Items[0].Count", "1e6"}, {"Pos[0]", "1.0000005"},
    };

    static void matches() throws Exception {
        CompoundTag root = Snbt.parseCompound(PATH_ROOT);
        for (int i = 0; i < MATCHES.length; i++) {
            String outcome;
            try {
                outcome = "ok " + Snbt.matches(Snbt.path(root, MATCHES[i][0]), MATCHES[i][1]);
            } catch (Throwable e) {
                outcome = "err " + error(e);
            }
            out.println("matches " + i + " " + esc(MATCHES[i][0]) + " " + esc(MATCHES[i][1]) + " " + outcome);
        }
    }

    // ---------------------------------------------------------------- numbers

    static void numbers() {
        // Edge floats and doubles, then seeded random bit patterns. The Rust test draws the same bits.
        List<Float> fl = new ArrayList<>();
        List<Double> dl = new ArrayList<>();
        for (int i = 1; i <= 300; i++) {
            fl.add(Float.intBitsToFloat(i));
            dl.add(Double.longBitsToDouble(i));
        }
        float[] fe = {0.0F, -0.0F, 1.0F, -1.0F, 0.1F, 0.001F, 9.999999E-4F, 1.0E7F, 9999999.0F, 1.0E-3F, Float.MAX_VALUE,
            Float.MIN_NORMAL, Float.NaN, Float.POSITIVE_INFINITY, Float.NEGATIVE_INFINITY, 1.0E10F, 3.0E10F,
            1.17549435E-38F, 2.0E-45F, 123456.79F, 1.0E-5F, 8.0E-45F};
        for (float f : fe) {
            fl.add(f);
        }
        double[] de = {0.0, -0.0, 1.0, -1.0, 0.1, 0.001, 9.999999999999998E-4, 1.0E7, 9999999.999999998, Double.MAX_VALUE,
            Double.MIN_NORMAL, Double.NaN, Double.POSITIVE_INFINITY, Double.NEGATIVE_INFINITY, 1.0E23, 2.0E23,
            5.0E-324, 1.0E-323, 9.9E-324, 2.2250738585072014E-308, 1.0 / 3.0, 2.0 / 3.0, 100.0, 1.0E22, 1.0E21,
            123456789012.0, 0.3, 4.35, 2.675, 1.0E-7, 5.0E-5};
        for (double d : de) {
            dl.add(d);
        }
        for (int e = -45; e <= 39; e++) {
            fl.add(Float.parseFloat("1e" + e));
            fl.add(Float.parseFloat("4.5e" + e));
        }
        for (int e = -324; e <= 308; e++) {
            dl.add(Double.parseDouble("1e" + e));
            dl.add(Double.parseDouble("9.5e" + e));
        }
        Random r = new Random(77);
        for (int i = 0; i < 6000; i++) {
            fl.add(Float.intBitsToFloat(r.nextInt()));
            dl.add(Double.longBitsToDouble(r.nextLong()));
        }
        for (float f : fl) {
            out.println("f2s " + Integer.toHexString(Float.floatToRawIntBits(f)) + " " + Float.toString(f));
        }
        for (double d : dl) {
            out.println("d2s " + Long.toHexString(Double.doubleToRawLongBits(d)) + " " + Double.toString(d));
        }
        // A million of each, as a checksum over the strings.
        r = new Random(78);
        CRC32 fc = new CRC32();
        CRC32 dc = new CRC32();
        for (int i = 0; i < 1000000; i++) {
            fc.update(Float.toString(Float.intBitsToFloat(r.nextInt())).getBytes());
            fc.update(Float.toString((float) r.nextInt(1000000) / 1000.0F).getBytes());
            dc.update(Double.toString(Double.longBitsToDouble(r.nextLong())).getBytes());
            dc.update(Double.toString(r.nextInt(10000000) / 10000.0).getBytes());
        }
        out.println("f2s-crc 78 1000000 " + fc.getValue());
        out.println("d2s-crc 78 1000000 " + dc.getValue());
        // Parsing: random decimal text, as Snbt's NUMBER pattern lets through.
        r = new Random(79);
        for (int i = 0; i < 3000; i++) {
            StringBuilder sb = new StringBuilder();
            if (r.nextInt(4) == 0) {
                sb.append('-');
            }
            int digits = 1 + r.nextInt(25);
            for (int d = 0; d < digits; d++) {
                sb.append((char) ('0' + r.nextInt(10)));
            }
            if (r.nextBoolean()) {
                sb.insert(sb.length() - r.nextInt(digits), '.');
            }
            if (r.nextBoolean()) {
                sb.append('e').append(r.nextInt(700) - 350);
            }
            String s = sb.toString();
            out.println("parse " + s + " " + Integer.toHexString(Float.floatToRawIntBits(Float.parseFloat(s))) + " "
                + Long.toHexString(Double.doubleToRawLongBits(Double.parseDouble(s))));
        }
    }
}
