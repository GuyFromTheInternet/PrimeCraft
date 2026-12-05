package net.minecraft.world.level.biome;

import java.util.Arrays;
import net.minecraft.world.level.ChunkPos;

public class FixedBiomeSource extends BiomeSource {
    private Biome biome;
    private double temperature;
    private double downfall;

    public FixedBiomeSource(Biome biome, double temperature, double downfall) {
        this.biome = biome;
        this.temperature = temperature;
        this.downfall = downfall;
    }

    public BiomeSource copy() {
        return new FixedBiomeSource(this.biome, this.temperature, this.downfall);
    }

    public Biome getBiome(ChunkPos chunk) {
        return this.biome;
    }

    public Biome getBiome(int x, int z) {
        return this.biome;
    }

    public double getTemperature(int x, int z) {
        return this.temperature;
    }

    public Biome[] getBiomeBlock(int x, int z, int w, int h) {
        this.biomes = this.getBiomeBlock(this.biomes, x, z, w, h);
        return this.biomes;
    }

    public double[] getTemperatureBlock(double[] temperatures, int x, int z, int w, int h) {
        if (temperatures == null || temperatures.length < w * h) {
            temperatures = new double[w * h];
        }

        Arrays.fill(temperatures, 0, w * h, this.temperature);
        return temperatures;
    }

    public Biome[] getBiomeBlock(Biome[] biomes, int x, int z, int w, int h) {
        if (biomes == null || biomes.length < w * h) {
            biomes = new Biome[w * h];
        }

        if (this.temperatures == null || this.temperatures.length < w * h) {
            this.temperatures = new double[w * h];
            this.downfalls = new double[w * h];
        }

        Arrays.fill(biomes, 0, w * h, this.biome);
        Arrays.fill(this.downfalls, 0, w * h, this.downfall);
        Arrays.fill(this.temperatures, 0, w * h, this.temperature);
        return biomes;
    }
}
