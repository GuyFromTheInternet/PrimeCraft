package net.minecraft.world.level.levelgen.synth;

import java.util.Random;

public class SimplexNoise {
    private static int[][] grad3 = new int[][]{
        {1, 1, 0}, {-1, 1, 0}, {1, -1, 0}, {-1, -1, 0}, {1, 0, 1}, {-1, 0, 1}, {1, 0, -1}, {-1, 0, -1}, {0, 1, 1}, {0, -1, 1}, {0, 1, -1}, {0, -1, -1}
    };
    private int[] p = new int[512];
    public double xo;
    public double yo;
    public double zo;
    private static final double F2 = 0.5 * (Math.sqrt(3.0) - 1.0);
    private static final double G2 = (3.0 - Math.sqrt(3.0)) / 6.0;

    public SimplexNoise() {
        this(new Random());
    }

    public SimplexNoise(Random random) {
        this.xo = random.nextDouble() * 256.0;
        this.yo = random.nextDouble() * 256.0;
        this.zo = random.nextDouble() * 256.0;
        int i = 0;

        while (i < 256) {
            this.p[i] = i++;
        }

        for (int j = 0; j < 256; j++) {
            int j2 = random.nextInt(256 - j) + j;
            int tmp = this.p[j];
            this.p[j] = this.p[j2];
            this.p[j2] = tmp;
            this.p[j + 256] = this.p[j];
        }
    }

    private static int fastfloor(double x) {
        return x > 0.0 ? (int)x : (int)x - 1;
    }

    private static double dot(int[] g, double x, double y) {
        return g[0] * x + g[1] * y;
    }

    public void add(double[] buffer, double x, double y, int xSize, int ySize, double xs, double ys, double pow) {
        int pp = 0;

        for (int i = 0; i < xSize; i++) {
            double xx = (x + i) * xs + this.xo;

            for (int j = 0; j < ySize; j++) {
                double yy = (y + j) * ys + this.yo;
                double s = (xx + yy) * F2;
                int xf = fastfloor(xx + s);
                int yf = fastfloor(yy + s);
                double t = (xf + yf) * G2;
                double xo = xf - t;
                double yo = yf - t;
                double x0 = xx - xo;
                double y0 = yy - yo;
                byte i1;
                byte j1;
                if (x0 > y0) {
                    i1 = 1;
                    j1 = 0;
                } else {
                    i1 = 0;
                    j1 = 1;
                }

                double x1 = x0 - i1 + G2;
                double y1 = y0 - j1 + G2;
                double x2 = x0 - 1.0 + 2.0 * G2;
                double y2 = y0 - 1.0 + 2.0 * G2;
                int X = xf & 0xFF;
                int Y = yf & 0xFF;
                int gi0 = this.p[X + this.p[Y]] % 12;
                int gi1 = this.p[X + i1 + this.p[Y + j1]] % 12;
                int gi2 = this.p[X + 1 + this.p[Y + 1]] % 12;
                double t0 = 0.5 - x0 * x0 - y0 * y0;
                double n0;
                if (t0 < 0.0) {
                    n0 = 0.0;
                } else {
                    t0 *= t0;
                    n0 = t0 * t0 * dot(grad3[gi0], x0, y0);
                }

                double t1 = 0.5 - x1 * x1 - y1 * y1;
                double n1;
                if (t1 < 0.0) {
                    n1 = 0.0;
                } else {
                    t1 *= t1;
                    n1 = t1 * t1 * dot(grad3[gi1], x1, y1);
                }

                double t2 = 0.5 - x2 * x2 - y2 * y2;
                double n2;
                if (t2 < 0.0) {
                    n2 = 0.0;
                } else {
                    t2 *= t2;
                    n2 = t2 * t2 * dot(grad3[gi2], x2, y2);
                }

                buffer[pp++] += 70.0 * (n0 + n1 + n2) * pow;
            }
        }
    }
}
