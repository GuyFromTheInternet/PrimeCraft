package util;

public class Mth {
    private static float[] sin = new float[65536];

    public static final float sin(float i) {
        return sin[(int)(i * 10430.378F) & 65535];
    }

    public static final float cos(float i) {
        return sin[(int)(i * 10430.378F + 16384.0F) & 65535];
    }

    public static final float sqrt(float x) {
        return (float)Math.sqrt(x);
    }

    public static final float sqrt(double x) {
        return (float)Math.sqrt(x);
    }

    public static int floor(float v) {
        int i = (int)v;
        return v < i ? i - 1 : i;
    }

    public static int floor(double v) {
        int i = (int)v;
        return v < i ? i - 1 : i;
    }

    public static float abs(float v) {
        return v >= 0.0F ? v : -v;
    }

    public static double asbMax(double a, double b) {
        if (a < 0.0) {
            a = -a;
        }

        if (b < 0.0) {
            b = -b;
        }

        return a > b ? a : b;
    }

    public static int intFloorDiv(int a, int b) {
        return a < 0 ? -((-a - 1) / b) - 1 : a / b;
    }

    public static boolean isEmpty(String s) {
        return s == null || s.length() == 0;
    }

    static {
        for (int i = 0; i < 65536; i++) {
            sin[i] = (float)Math.sin(i * Math.PI * 2.0 / 65536.0);
        }
    }
}
