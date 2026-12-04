package net.minecraft.world.level.levelgen.synth;

import java.util.Random;

public class PerlinSimplexNoise extends Synth {
    private SimplexNoise[] noiseLevels;
    private int levels;

    public PerlinSimplexNoise(Random random, int levels) {
        this.levels = levels;
        this.noiseLevels = new SimplexNoise[levels];

        for (int i = 0; i < levels; i++) {
            this.noiseLevels[i] = new SimplexNoise(random);
        }
    }

    public double[] getRegion(double[] sr, double x, double y, int xSize, int zSize, double xScale, double zScale, double freqMul) {
        return this.getRegion(sr, x, y, xSize, zSize, xScale, zScale, freqMul, 0.5);
    }

    public double[] getRegion(double[] buffer, double x, double y, int ySize, int zSize, double xScale, double yScale, double freqMul, double ampMul) {
        xScale /= 1.5;
        yScale /= 1.5;
        if (buffer != null && buffer.length >= ySize * zSize) {
            for (int i = 0; i < buffer.length; i++) {
                buffer[i] = 0.0;
            }
        } else {
            buffer = new double[ySize * zSize];
        }

        double amp = 1.0;
        double pow = 1.0;

        for (int i = 0; i < this.levels; i++) {
            this.noiseLevels[i].add(buffer, x, y, ySize, zSize, xScale * pow, yScale * pow, 0.55 / amp);
            pow *= freqMul;
            amp *= ampMul;
        }

        return buffer;
    }
}
