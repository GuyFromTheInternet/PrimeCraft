import java.util.Random;

/**
 * Prints reference values from the real JVM for pc-core's parity tests (crates/core/tests/java_parity.rs).
 *
 *   java tools/java-ref/JavaRef.java > crates/core/tests/data/java_ref.txt
 *
 * Keep this file ASCII (other characters as backslash-u escapes): Java 17 reads sources in the platform charset.
 *
 * Each line is "<key> <value...>". Doubles and floats are printed as raw bits in hex, so nothing is lost to decimal
 * formatting. Add keys freely; the Rust side ignores keys it does not test.
 */
public class JavaRef {
    static final long[] SEEDS = {0L, 1L, 42L, -1L, 8675309L, 0x5DEECE66DL, Long.MIN_VALUE, Long.MAX_VALUE, 123456789012345L};
    static final int[] BOUNDS = {1, 2, 3, 7, 10, 16, 100, 1000, 1 << 30, (1 << 30) + 1, Integer.MAX_VALUE};

    public static void main(String[] args) {
        StringBuilder out = new StringBuilder();
        for (long seed : SEEDS) {
            Random r = new Random(seed);
            out.append("int ").append(seed);
            for (int i = 0; i < 16; i++) out.append(' ').append(r.nextInt());
            out.append('\n');

            for (int bound : BOUNDS) {
                r = new Random(seed);
                out.append("intb ").append(seed).append(' ').append(bound);
                for (int i = 0; i < 16; i++) out.append(' ').append(r.nextInt(bound));
                out.append('\n');
            }

            r = new Random(seed);
            out.append("long ").append(seed);
            for (int i = 0; i < 8; i++) out.append(' ').append(r.nextLong());
            out.append('\n');

            r = new Random(seed);
            out.append("float ").append(seed);
            for (int i = 0; i < 8; i++) out.append(' ').append(Integer.toHexString(Float.floatToRawIntBits(r.nextFloat())));
            out.append('\n');

            r = new Random(seed);
            out.append("double ").append(seed);
            for (int i = 0; i < 8; i++) out.append(' ').append(Long.toHexString(Double.doubleToRawLongBits(r.nextDouble())));
            out.append('\n');

            r = new Random(seed);
            out.append("bool ").append(seed);
            for (int i = 0; i < 16; i++) out.append(' ').append(r.nextBoolean() ? 1 : 0);
            out.append('\n');

            r = new Random(seed);
            out.append("gauss ").append(seed);
            for (int i = 0; i < 64; i++) out.append(' ').append(Long.toHexString(Double.doubleToRawLongBits(r.nextGaussian())));
            out.append('\n');

            // Mixed calls, as game code makes them: the same generator, different methods in turn.
            r = new Random(seed);
            out.append("mixed ").append(seed);
            for (int i = 0; i < 8; i++) {
                out.append(' ').append(r.nextInt(16));
                out.append(' ').append(Integer.toHexString(Float.floatToRawIntBits(r.nextFloat())));
                out.append(' ').append(Long.toHexString(Double.doubleToRawLongBits(r.nextGaussian())));
                out.append(' ').append(r.nextLong());
            }
            out.append('\n');
        }

        // StrictMath.log (fdlibm), which nextGaussian uses, over awkward inputs and a sweep.
        out.append("log");
        double[] logs = {1.0, 2.0, 0.5, 1e-300, 4.9e-324, 1.0000001, 0.9999999, 123456.789, 1e300, Math.E, 0.1, 0.75, 1.5};
        for (double x : logs) {
            out.append(' ').append(Long.toHexString(Double.doubleToRawLongBits(x)))
               .append(':').append(Long.toHexString(Double.doubleToRawLongBits(StrictMath.log(x))));
        }
        Random sweep = new Random(99L);
        for (int i = 0; i < 2000; i++) {
            double x = sweep.nextDouble() * Math.pow(10, sweep.nextInt(20) - 10);
            out.append(' ').append(Long.toHexString(Double.doubleToRawLongBits(x)))
               .append(':').append(Long.toHexString(Double.doubleToRawLongBits(StrictMath.log(x))));
        }
        out.append('\n');

        // util.Mth's sine table, built as b1.7.3 builds it: a hash over every entry, plus spot values.
        int hash = 0;
        float[] sin = new float[65536];
        for (int i = 0; i < 65536; i++) {
            sin[i] = (float)Math.sin(i * Math.PI * 2.0 / 65536.0);
            hash = hash * 31 + Float.floatToRawIntBits(sin[i]);
        }
        out.append("mth_sin_hash ").append(hash).append('\n');
        out.append("mth_sin");
        for (int i = 0; i < 65536; i += 4099) out.append(' ').append(i).append(':').append(Integer.toHexString(Float.floatToRawIntBits(sin[i])));
        out.append('\n');

        // String.hashCode, which seeds worlds typed as text.
        String[] strings = {"", "a", "PrimeCraft", "Glacier", "404", "\u041a\u043e\u043d\u0441\u0435\u043d\u0442", "The quick brown fox jumps over the lazy dog"};
        out.append("strhash");
        for (String s : strings) out.append(' ').append(s.hashCode());
        out.append('\n');

        // java.awt.Color.HSBtoRGB, which b1.7.3's Biome.getSkyColor uses.
        out.append("hsb");
        Random hsb = new Random(7L);
        for (int i = 0; i < 400; i++) {
            float h = hsb.nextFloat() * 4.0F - 2.0F, sat = i % 10 == 0 ? 0.0F : hsb.nextFloat(), br = hsb.nextFloat();
            out.append(' ').append(Integer.toHexString(Float.floatToRawIntBits(h)))
               .append(':').append(Integer.toHexString(Float.floatToRawIntBits(sat)))
               .append(':').append(Integer.toHexString(Float.floatToRawIntBits(br)))
               .append(':').append(java.awt.Color.HSBtoRGB(h, sat, br));
        }
        out.append('\n');

        System.out.print(out);
    }
}
