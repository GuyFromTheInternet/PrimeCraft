package net.minecraft.world.level.levelgen.synth;

import java.util.Random;

public class ImprovedNoise extends Synth {
    private int[] p = new int[512];
    public double xo;
    public double yo;
    public double zo;

    public ImprovedNoise() {
        this(new Random());
    }

    public ImprovedNoise(Random random) {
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

    public double noise(double x, double y, double z) {
        double x2 = x + this.xo;
        double y2 = y + this.yo;
        double z2 = z + this.zo;
        int xf = (int)x2;
        int yf = (int)y2;
        int zf = (int)z2;
        if (x2 < xf) {
            xf--;
        }

        if (y2 < yf) {
            yf--;
        }

        if (z2 < zf) {
            zf--;
        }

        int X = xf & 0xFF;
        int Y = yf & 0xFF;
        int Z = zf & 0xFF;
        x2 -= xf;
        y2 -= yf;
        z2 -= zf;
        double u = x2 * x2 * x2 * (x2 * (x2 * 6.0 - 15.0) + 10.0);
        double v = y2 * y2 * y2 * (y2 * (y2 * 6.0 - 15.0) + 10.0);
        double w = z2 * z2 * z2 * (z2 * (z2 * 6.0 - 15.0) + 10.0);
        int A = this.p[X] + Y;
        int AA = this.p[A] + Z;
        int AB = this.p[A + 1] + Z;
        int B = this.p[X + 1] + Y;
        int BA = this.p[B] + Z;
        int BB = this.p[B + 1] + Z;
        return this.lerp(
            w,
            this.lerp(
                v,
                this.lerp(u, this.grad(this.p[AA], x2, y2, z2), this.grad(this.p[BA], x2 - 1.0, y2, z2)),
                this.lerp(u, this.grad(this.p[AB], x2, y2 - 1.0, z2), this.grad(this.p[BB], x2 - 1.0, y2 - 1.0, z2))
            ),
            this.lerp(
                v,
                this.lerp(u, this.grad(this.p[AA + 1], x2, y2, z2 - 1.0), this.grad(this.p[BA + 1], x2 - 1.0, y2, z2 - 1.0)),
                this.lerp(u, this.grad(this.p[AB + 1], x2, y2 - 1.0, z2 - 1.0), this.grad(this.p[BB + 1], x2 - 1.0, y2 - 1.0, z2 - 1.0))
            )
        );
    }

    public final double lerp(double t, double a, double b) {
        return a + t * (b - a);
    }

    public final double grad2(int hash, double x, double z) {
        int h = hash & 15;
        double u = (1 - ((h & 8) >> 3)) * x;
        double v = h < 4 ? 0.0 : (h != 12 && h != 14 ? z : x);
        return ((h & 1) == 0 ? u : -u) + ((h & 2) == 0 ? v : -v);
    }

    public final double grad(int hash, double x, double y, double z) {
        int h = hash & 15;
        double u = h < 8 ? x : y;
        double v = h < 4 ? y : (h != 12 && h != 14 ? z : x);
        return ((h & 1) == 0 ? u : -u) + ((h & 2) == 0 ? v : -v);
    }

    public double getValue(double x, double y) {
        return this.noise(x, y, 0.0);
    }

    public void add(double[] buffer, double x, double y, double z, int xSize, int ySize, int zSize, double xs, double ys, double zs, double pow) {
        if (ySize == 1) {
            int A = 0;
            int AA = 0;
            int B = 0;
            int BA = 0;
            double vv0 = 0.0;
            double vv2 = 0.0;
            int pp = 0;
            double scale = 1.0 / pow;

            for (int xx = 0; xx < xSize; xx++) {
                double x2 = (x + xx) * xs + this.xo;
                int xf = (int)x2;
                if (x2 < xf) {
                    xf--;
                }

                int X = xf & 0xFF;
                x2 -= xf;
                double t = x2 * x2 * x2 * (x2 * (x2 * 6.0 - 15.0) + 10.0);

                for (int zz = 0; zz < zSize; zz++) {
                    double z2 = (z + zz) * zs + this.zo;
                    int zf = (int)z2;
                    if (z2 < zf) {
                        zf--;
                    }

                    int Z = zf & 0xFF;
                    z2 -= zf;
                    double w = z2 * z2 * z2 * (z2 * (z2 * 6.0 - 15.0) + 10.0);
                    A = this.p[X] + 0;
                    AA = this.p[A] + Z;
                    B = this.p[X + 1] + 0;
                    BA = this.p[B] + Z;
                    vv0 = this.lerp(t, this.grad2(this.p[AA], x2, z2), this.grad(this.p[BA], x2 - 1.0, 0.0, z2));
                    vv2 = this.lerp(t, this.grad(this.p[AA + 1], x2, 0.0, z2 - 1.0), this.grad(this.p[BA + 1], x2 - 1.0, 0.0, z2 - 1.0));
                    double val = this.lerp(w, vv0, vv2);
                    buffer[pp++] += val * scale;
                }
            }
        } else {
            int pp = 0;
            double scale = 1.0 / pow;
            int yOld = -1;
            int A = 0;
            int AA = 0;
            int AB = 0;
            int B = 0;
            int BA = 0;
            int BB = 0;
            double a = 0.0;
            double b = 0.0;
            double a2 = 0.0;
            double b2 = 0.0;

            for (int i = 0; i < xSize; i++) {
                double x2 = (x + i) * xs + this.xo;
                int xf = (int)x2;
                if (x2 < xf) {
                    xf--;
                }

                int X = xf & 0xFF;
                x2 -= xf;
                double u = x2 * x2 * x2 * (x2 * (x2 * 6.0 - 15.0) + 10.0);

                for (int j = 0; j < zSize; j++) {
                    double z2 = (z + j) * zs + this.zo;
                    int zf = (int)z2;
                    if (z2 < zf) {
                        zf--;
                    }

                    int Z = zf & 0xFF;
                    z2 -= zf;
                    double t = z2 * z2 * z2 * (z2 * (z2 * 6.0 - 15.0) + 10.0);

                    for (int yy = 0; yy < ySize; yy++) {
                        double y2 = (y + yy) * ys + this.yo;
                        int yf = (int)y2;
                        if (y2 < yf) {
                            yf--;
                        }

                        int Y = yf & 0xFF;
                        y2 -= yf;
                        double v = y2 * y2 * y2 * (y2 * (y2 * 6.0 - 15.0) + 10.0);
                        if (yy == 0 || Y != yOld) {
                            yOld = Y;
                            A = this.p[X] + Y;
                            AA = this.p[A] + Z;
                            AB = this.p[A + 1] + Z;
                            B = this.p[X + 1] + Y;
                            BA = this.p[B] + Z;
                            BB = this.p[B + 1] + Z;
                            a = this.lerp(u, this.grad(this.p[AA], x2, y2, z2), this.grad(this.p[BA], x2 - 1.0, y2, z2));
                            b = this.lerp(u, this.grad(this.p[AB], x2, y2 - 1.0, z2), this.grad(this.p[BB], x2 - 1.0, y2 - 1.0, z2));
                            a2 = this.lerp(u, this.grad(this.p[AA + 1], x2, y2, z2 - 1.0), this.grad(this.p[BA + 1], x2 - 1.0, y2, z2 - 1.0));
                            b2 = this.lerp(u, this.grad(this.p[AB + 1], x2, y2 - 1.0, z2 - 1.0), this.grad(this.p[BB + 1], x2 - 1.0, y2 - 1.0, z2 - 1.0));
                        }

                        double v0 = this.lerp(v, a, b);
                        double v1 = this.lerp(v, a2, b2);
                        double val = this.lerp(t, v0, v1);
                        buffer[pp++] += val * scale;
                    }
                }
            }
        }
    }
}
