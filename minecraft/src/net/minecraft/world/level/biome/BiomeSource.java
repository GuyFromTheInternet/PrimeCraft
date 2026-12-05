package net.minecraft.world.level.biome;

import java.util.Random;
import net.minecraft.world.level.ChunkPos;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.levelgen.synth.PerlinSimplexNoise;

public class BiomeSource {
    private PerlinSimplexNoise temperatureMap;
    private PerlinSimplexNoise downfallMap;
    private PerlinSimplexNoise noiseMap;
    public double[] temperatures;
    public double[] downfalls;
    public double[] noises;
    public Biome[] biomes;

    protected BiomeSource() {
    }

    public BiomeSource(Level level) {
        this.temperatureMap = new PerlinSimplexNoise(new Random(level.getSeed() * 9871L), 4);
        this.downfallMap = new PerlinSimplexNoise(new Random(level.getSeed() * 39811L), 4);
        this.noiseMap = new PerlinSimplexNoise(new Random(level.getSeed() * 543321L), 2);
    }

    /**
     * A biome source that answers as this one does and shares its noise, which is only ever read, but keeps its results
     * in arrays of its own (temperatures, downfalls, biomes): for another thread, since two threads must not share
     * those.
     */
    public BiomeSource copy() {
        BiomeSource copy = new BiomeSource();
        copy.temperatureMap = this.temperatureMap;
        copy.downfallMap = this.downfallMap;
        copy.noiseMap = this.noiseMap;
        return copy;
    }

    public Biome getBiome(ChunkPos chunk) {
        return this.getBiome(chunk.x << 4, chunk.z << 4);
    }

    public Biome getBiome(int x, int z) {
        return this.getBiomeBlock(x, z, 1, 1)[0];
    }

    public double getTemperature(int x, int z) {
        this.temperatures = this.temperatureMap.getRegion(this.temperatures, x, z, 1, 1, 0.025F, 0.025F, 0.5);
        return this.temperatures[0];
    }

    public Biome[] getBiomeBlock(int x, int z, int w, int h) {
        this.biomes = this.getBiomeBlock(this.biomes, x, z, w, h);
        return this.biomes;
    }

    public double[] getTemperatureBlock(double[] temperatures, int x, int z, int w, int h) {
        if (temperatures == null || temperatures.length < w * h) {
            temperatures = new double[w * h];
        }

        temperatures = this.temperatureMap.getRegion(temperatures, x, z, w, h, 0.025F, 0.025F, 0.25);
        this.noises = this.noiseMap.getRegion(this.noises, x, z, w, h, 0.25, 0.25, 0.5882352941176471);
        int pp = 0;

        for (int yy = 0; yy < w; yy++) {
            for (int xx = 0; xx < h; xx++) {
                double noise = this.noises[pp] * 1.1 + 0.5;
                double split2 = 0.01;
                double split1 = 1.0 - split2;
                double temperature = (temperatures[pp] * 0.15 + 0.7) * split1 + noise * split2;
                temperature = 1.0 - (1.0 - temperature) * (1.0 - temperature);
                if (temperature < 0.0) {
                    temperature = 0.0;
                }

                if (temperature > 1.0) {
                    temperature = 1.0;
                }

                temperatures[pp] = temperature;
                pp++;
            }
        }

        return temperatures;
    }

    public Biome[] getBiomeBlock(Biome[] biomes, int x, int z, int w, int h) {
        if (biomes == null || biomes.length < w * h) {
            biomes = new Biome[w * h];
        }

        this.temperatures = this.temperatureMap.getRegion(this.temperatures, x, z, w, w, 0.025F, 0.025F, 0.25);
        this.downfalls = this.downfallMap.getRegion(this.downfalls, x, z, w, w, 0.05F, 0.05F, 0.3333333333333333);
        this.noises = this.noiseMap.getRegion(this.noises, x, z, w, w, 0.25, 0.25, 0.5882352941176471);
        int pp = 0;

        for (int yy = 0; yy < w; yy++) {
            for (int xx = 0; xx < h; xx++) {
                double noise = this.noises[pp] * 1.1 + 0.5;
                double split2 = 0.01;
                double split1 = 1.0 - split2;
                double temperature = (this.temperatures[pp] * 0.15 + 0.7) * split1 + noise * split2;
                split2 = 0.002;
                split1 = 1.0 - split2;
                double downfall = (this.downfalls[pp] * 0.15 + 0.5) * split1 + noise * split2;
                temperature = 1.0 - (1.0 - temperature) * (1.0 - temperature);
                if (temperature < 0.0) {
                    temperature = 0.0;
                }

                if (downfall < 0.0) {
                    downfall = 0.0;
                }

                if (temperature > 1.0) {
                    temperature = 1.0;
                }

                if (downfall > 1.0) {
                    downfall = 1.0;
                }

                this.temperatures[pp] = temperature;
                this.downfalls[pp] = downfall;
                biomes[pp++] = Biome.getBiome(temperature, downfall);
            }
        }

        return biomes;
    }
}
