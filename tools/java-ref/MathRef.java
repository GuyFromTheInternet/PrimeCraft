import java.io.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.Random;

/**
 * Reference values of Math.sin and Math.cos from HotSpot, for pc-core's parity test of pc_core::java::{sin, cos}
 * (crates/core/tests/java_math_parity.rs). Run it on JDK 25.0.1 on x86-64, the JVM the Java PrimeCraft runs on:
 *
 *   "C:/Program Files/Java/jdk-25/bin/java.exe" tools/java-ref/MathRef.java all crates/core/tests/data/java_math.txt
 *
 * The first argument says what to write:
 *   "standard": the explicit cases and the digests of the ranges the normal test checks;
 *   "all": those, then the digests of the long sweep (the #[ignore] test), which takes a few minutes.
 * The file is written through a ".new" file renamed at the end, so a failed run leaves no truncated reference.
 *
 * To show that the interpreter and the compilers agree, run it in each mode and compare the files:
 *   java -Xint ... standard int.txt;  java -XX:TieredStopAtLevel=1 ... standard c1.txt;  java ... standard c2.txt
 * Without -Xint the program also computes everything twice, the second time after the JIT has compiled the loops,
 * and stops if the two passes differ.
 *
 * Inputs come from java.util.Random with fixed seeds, made in the same way by the Rust test (pc_core::JavaRandom is
 * the same generator), so only results need checking in. Each range has a digest of its inputs and of the sin and cos
 * results: FNV-1a 64 over each value's raw bits as 8 bytes, little-endian. "case" lines give the inputs and results
 * in hex: every special case and edge, and the first inputs of each range, so that a failure says where.
 *
 * Lines:
 *   range <name> <seed> <count> <input digest> <sin digest> <cos digest>
 *   sweep <name> <seed> <count> <input digest> <sin digest> <cos digest>
 *   case <tag> <x> <sin x> <cos x>
 * Hex is unpadded lower case, as Long.toHexString gives it. Keep this file ASCII.
 */
public class MathRef {
    static final long SIGN = 0x8000000000000000L;
    static final long FRACTION = 0x000FFFFFFFFFFFFFL;

    /** The random ranges: name, seed, inputs in the normal test, inputs in the long sweep. */
    static final String[] NAMES = {
        "tiny", "subnormal", "small", "unit", "medium", "main_top", "huge", "huge_low", "pi4", "pi32", "bits",
        "deg", "tree", "throw",
    };
    static final int[] COUNTS = {
        100000, 50000, 200000, 300000, 300000, 200000, 400000, 200000, 300000, 300000, 300000,
        300000, 200000, 200000,
    };
    static final int[] SWEEP_COUNTS = {
        10000000, 5000000, 20000000, 40000000, 40000000, 30000000, 60000000, 30000000, 40000000, 40000000, 40000000,
        40000000, 20000000, 20000000,
    };
    /** The fixed ranges, which take no random numbers: name and count. */
    static final String[] FIXED = {"exponents", "edges", "deg_grid"};
    /** Thresholds the stubs test, with the doubles on both sides of each in the "edges" range. */
    static final long[] EDGES = edges();
    static final int EDGE_SPAN = 64;
    /** How many of each range's first inputs become explicit cases. */
    static final int FIRST = 64;

    static long seed(int range) {
        return 0x5EED_0000L + range;
    }

    static double bits(long b) {
        return Double.longBitsToDouble(b);
    }

    static long raw(double d) {
        return Double.doubleToRawLongBits(d);
    }

    /** The next input of a random range, from its generator r. Each makes its random calls in a fixed order. */
    static double gen(String name, Random r) {
        switch (name) {
            case "tiny": {
                // |x| < 2^-252: exponent fields 0 to 0x302, zeros and subnormals included.
                long fraction = r.nextLong() & (SIGN | FRACTION);
                return bits(fraction | ((long) r.nextInt(0x303) << 52));
            }
            case "subnormal":
                return bits(r.nextLong() & (SIGN | FRACTION));
            case "small": {
                // 2^-252 <= |x| < 1, every exponent equally likely.
                long fraction = r.nextLong() & (SIGN | FRACTION);
                return bits(fraction | ((long) (0x303 + r.nextInt(0x3FF - 0x303)) << 52));
            }
            case "unit":
                return (r.nextDouble() * 4.0 - 2.0) * Math.PI;
            case "medium": {
                // 1 <= |x| < 65536, every exponent equally likely.
                long fraction = r.nextLong() & (SIGN | FRACTION);
                return bits(fraction | ((long) (0x3FF + r.nextInt(0x40F - 0x3FF)) << 52));
            }
            case "main_top":
                // Uniform up to the main path's end, 90112.
                return (r.nextDouble() * 2.0 - 1.0) * 90112.0;
            case "huge": {
                // 65536 <= |x| <= Double.MAX_VALUE, every exponent equally likely: the main path's last exponent and
                // every window of 2/pi the large reduction uses.
                long fraction = r.nextLong() & (SIGN | FRACTION);
                return bits(fraction | ((long) (0x40F + r.nextInt(0x7FF - 0x40F)) << 52));
            }
            case "huge_low": {
                double v = 90112.0 + r.nextDouble() * 16777216.0;
                return r.nextBoolean() ? -v : v;
            }
            case "pi4": {
                // Near k * pi/4, for k of every size up to 2^62, moved by up to 4 ulps.
                long big = r.nextLong();
                long k = 1 + (big >>> (1 + r.nextInt(62)));
                long b = raw((double) k * (Math.PI / 4.0)) + (r.nextInt(9) - 4);
                return bits(r.nextBoolean() ? b | SIGN : b);
            }
            case "pi32": {
                // Near N * pi/32 and (N + 1/2) * pi/32: where the table entry and the rounding of N change.
                long n = 1 + r.nextInt(1 << 21);
                double half = r.nextBoolean() ? 0.5 : 0.0;
                long b = raw((n + half) * (Math.PI / 32.0)) + (r.nextInt(9) - 4);
                return bits(r.nextBoolean() ? b | SIGN : b);
            }
            case "bits":
                // Any double: NaNs and infinities come up once in 2048.
                return bits(r.nextLong());
            case "deg": {
                // Boat: Math.cos(this.yRot * Math.PI / 180.0), with a float yaw.
                float f;
                switch (r.nextInt(3)) {
                    case 0: f = r.nextFloat() * 720.0F - 360.0F; break;
                    case 1: f = (r.nextFloat() - 0.5F) * 2.0E6F; break;
                    default: f = Float.intBitsToFloat(r.nextInt()); break; // any float, NaN included
                }
                return f * Math.PI / 180.0;
            }
            case "tree":
                // BasicTree: double angle = this.rnd.nextFloat() * 2.0 * 3.14159;
                return r.nextFloat() * 2.0 * 3.14159;
            case "throw": {
                // Player: float dir2 = this.random.nextFloat() * (float) Math.PI * 2.0F; Math.cos(dir2)
                float dir2 = r.nextFloat() * (float) Math.PI * 2.0F;
                return dir2;
            }
            default:
                throw new IllegalArgumentException(name);
        }
    }

    /** The i-th input of a fixed range. */
    static double fixed(String name, int i) {
        switch (name) {
            case "exponents": {
                // Every exponent field, with four fractions, both signs.
                long[] fractions = {0L, 1L, 0x8000000000000L, FRACTION};
                long e = i >> 3;
                long b = (e << 52) | fractions[(i >> 1) & 3];
                return bits((i & 1) != 0 ? b | SIGN : b);
            }
            case "edges": {
                int per = 4 * EDGE_SPAN;
                long b = EDGES[i / per] + (i % per) / 2 - EDGE_SPAN;
                return bits((i & 1) != 0 ? b | SIGN : b);
            }
            case "deg_grid":
                // Every quarter degree in two turns each way, as a float yaw: Boat's expression.
                return ((i - 2880) * 0.25F) * Math.PI / 180.0;
            default:
                throw new IllegalArgumentException(name);
        }
    }

    static int fixedCount(String name) {
        switch (name) {
            case "exponents": return 2048 * 8;
            case "edges": return EDGES.length * 4 * EDGE_SPAN;
            case "deg_grid": return 5761;
            default: throw new IllegalArgumentException(name);
        }
    }

    static long[] edges() {
        // 2^-1022 (subnormals end), 2^-252 (the main path starts), 90112 (it ends), 2^1024 (infinity), and for each
        // window of 2/pi the large reduction reads, the exponents where the window starts and where its shift wraps.
        long[] list = new long[4 + 2 * 33];
        int n = 0;
        list[n++] = 0x0010000000000000L;
        list[n++] = 0x3030000000000000L;
        list[n++] = 0x40F6000000000000L;
        list[n++] = 0x7FF0000000000000L;
        for (int j = 0; j <= 32; j++) {
            for (long e : new long[]{1014 + 32 * j, 1042 + 32 * j}) {
                if (e >= 0x40F && e <= 0x7FE) list[n++] = e << 52;
            }
        }
        return java.util.Arrays.copyOf(list, n);
    }

    /** Inputs that are hard or special on their own. */
    static double[] specials() {
        long[] b = {
            0L, SIGN, 1L, 1L | SIGN, FRACTION, FRACTION | SIGN, 0x0010000000000000L, 0x8010000000000000L,
            0x302FFFFFFFFFFFFFL, 0x3030000000000000L, 0x3030000000000001L, 0xB030000000000000L,
            0x40F5FFFFFFFFFFFFL, 0x40F6000000000000L, 0x40F6000000000001L, 0xC0F6000000000000L,
            0x40F0000000000000L, 0x7FEFFFFFFFFFFFFFL, 0xFFEFFFFFFFFFFFFFL, 0x7FEFFFFFFFFFFFFEL,
            0x7FF0000000000000L, 0xFFF0000000000000L,
            0x7FF8000000000000L, 0xFFF8000000000000L, 0x7FF0000000000001L, 0xFFF0000000000001L,
            0x7FF4000000000123L, 0x7FFC000000000123L, 0xFFF7FFFFFFFFFFFFL, 0x7FFFFFFFFFFFFFFFL, 0xFFFFFFFFFFFFFFFFL,
        };
        double[] d = {
            Math.PI, -Math.PI, Math.PI / 2, -Math.PI / 2, Math.PI / 4, Math.PI * 2, Math.PI * 1.5, Math.PI / 32,
            Math.PI / 64, 1.0, -1.0, 0.5, 2.0, 10.0, 100.0, 1000.0, 1e5, 1e6, 1e9, 1e15, 1e16, 1e22, 1e100, 1e300,
            Math.scalb(1.0, 1023), Math.scalb(1.0, 1000), Math.scalb(1.0, 60), Math.scalb(1.0, -1000),
            // The double closest to a multiple of pi/2 (Kahan and McDonald), and its neighbours.
            Math.scalb(6381956970095103.0, 797), Math.scalb(6381956970095102.0, 797),
            Math.scalb(6381956970095104.0, 797), Math.scalb(-6381956970095103.0, 797),
            Math.scalb(5706266371164947.0, 1), 1.0E22 * Math.PI,
        };
        double[] all = new double[b.length + d.length];
        for (int i = 0; i < b.length; i++) all[i] = bits(b[i]);
        System.arraycopy(d, 0, all, b.length, d.length);
        return all;
    }

    static long fnv(long h, long v) {
        for (int i = 0; i < 8; i++) {
            h ^= (v >>> (8 * i)) & 0xFF;
            h *= 0x100000001B3L;
        }
        return h;
    }

    static final long FNV_OFFSET = 0xCBF29CE484222325L;

    static String hex(double d) {
        return Long.toHexString(raw(d));
    }

    static void caseLine(StringBuilder out, String tag, double x) {
        out.append("case ").append(tag).append(' ').append(hex(x)).append(' ').append(hex(Math.sin(x))).append(' ')
            .append(hex(Math.cos(x))).append('\n');
    }

    /** Digests over count inputs of a random or a fixed range: of the inputs, of sin and of cos. */
    static String digests(String name, boolean random, long seed, int count) {
        Random r = new Random(seed);
        long hx = FNV_OFFSET, hs = FNV_OFFSET, hc = FNV_OFFSET;
        for (int i = 0; i < count; i++) {
            double x = random ? gen(name, r) : fixed(name, i);
            hx = fnv(hx, raw(x));
            hs = fnv(hs, raw(Math.sin(x)));
            hc = fnv(hc, raw(Math.cos(x)));
        }
        return name + ' ' + seed + ' ' + count + ' ' + Long.toHexString(hx) + ' ' + Long.toHexString(hs) + ' '
            + Long.toHexString(hc);
    }

    static String standard() {
        StringBuilder out = new StringBuilder();
        for (double x : specials()) caseLine(out, "special", x);
        for (long e : EDGES) {
            for (long k = -8; k < 8; k++) caseLine(out, "edge", bits(e + k));
        }
        for (int i = 0; i < NAMES.length; i++) {
            Random r = new Random(seed(i));
            for (int k = 0; k < FIRST; k++) caseLine(out, NAMES[i], gen(NAMES[i], r));
        }
        for (int i = 0; i < NAMES.length; i++) out.append("range ").append(digests(NAMES[i], true, seed(i), COUNTS[i])).append('\n');
        for (String name : FIXED) out.append("range ").append(digests(name, false, 0, fixedCount(name))).append('\n');
        return out.toString();
    }

    public static void main(String[] args) throws IOException {
        if (args.length != 2 || !(args[0].equals("standard") || args[0].equals("all"))) {
            System.err.println("usage: MathRef standard|all <out-file>");
            System.exit(2);
        }
        boolean interpreted = java.lang.management.ManagementFactory.getRuntimeMXBean().getInputArguments().stream()
            .anyMatch(a -> a.equals("-Xint"));
        String text = standard();
        if (!interpreted) {
            // The first pass ran partly interpreted and partly compiled; the second runs compiled.
            String again = standard();
            if (!again.equals(text)) throw new IllegalStateException("the warm pass differs from the cold one");
        }
        StringBuilder out = new StringBuilder(text);
        if (args[0].equals("all")) {
            for (int i = 0; i < NAMES.length; i++) {
                long t = System.nanoTime();
                out.append("sweep ").append(digests(NAMES[i], true, seed(i), SWEEP_COUNTS[i])).append('\n');
                System.err.printf("sweep %s: %d inputs, %.1f s%n", NAMES[i], SWEEP_COUNTS[i], (System.nanoTime() - t) / 1e9);
            }
        }
        Path path = Paths.get(args[1]);
        Path tmp = Paths.get(args[1] + ".new");
        Files.write(tmp, out.toString().getBytes(StandardCharsets.US_ASCII));
        Files.move(tmp, path, StandardCopyOption.REPLACE_EXISTING);
        System.err.println(System.getProperty("java.vm.name") + " " + System.getProperty("java.runtime.version")
            + (interpreted ? " (-Xint)" : "") + ": wrote " + path);
    }
}
