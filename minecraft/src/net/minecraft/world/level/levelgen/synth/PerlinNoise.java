package net.minecraft.world.level.levelgen.synth;

import java.util.Random;

public class PerlinNoise extends Synth {
    private ImprovedNoise[] noiseLevels;
    private int levels;

    public PerlinNoise(Random random, int levels) {
        this.levels = levels;
        this.noiseLevels = new ImprovedNoise[levels];

        for (int i = 0; i < levels; i++) {
            this.noiseLevels[i] = new ImprovedNoise(random);
        }
    }

    public double getValue(double x, double y) {
        double value = 0.0;
        double pow = 1.0;

        for (int i = 0; i < this.levels; i++) {
            value += this.noiseLevels[i].getValue(x * pow, y * pow) / pow;
            pow /= 2.0;
        }

        return value;
    }

    public double[] getRegion(double[] buffer, double x, double y, double z, int xSize, int ySize, int zSize, double xScale, double yScale, double zScale) {
        if (buffer == null) {
            buffer = new double[xSize * ySize * zSize];
        } else {
            for (int i = 0; i < buffer.length; i++) {
                buffer[i] = 0.0;
            }
        }

        double pow = 1.0;

        for (int i = 0; i < this.levels; i++) {
            this.noiseLevels[i].add(buffer, x, y, z, xSize, ySize, zSize, xScale * pow, yScale * pow, zScale * pow, pow);
            pow /= 2.0;
        }

        return buffer;
    }

    public double[] getRegion(double[] sr, int x, int z, int xSize, int zSize, double xScale, double zScale, double pow) {
        return this.getRegion(sr, x, 10.0, z, xSize, 1, zSize, xScale, 1.0, zScale);
    }
}
