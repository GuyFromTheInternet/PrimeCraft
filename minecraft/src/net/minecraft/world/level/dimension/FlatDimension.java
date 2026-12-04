package net.minecraft.world.level.dimension;

import net.minecraft.world.level.biome.Biome;
import net.minecraft.world.level.biome.FixedBiomeSource;
import net.minecraft.world.level.chunk.ChunkSource;
import net.minecraft.world.level.levelgen.FlatLevelSource;

/**
 * An overworld whose terrain is flat layers in a single plains biome, so grass and leaf colours are the same everywhere.
 * The dimension is not stored with the level: reopening the level without it generates new chunks as normal terrain.
 */
public class FlatDimension extends NormalDimension {
    private final String layers;

    public FlatDimension() {
        this(FlatLevelSource.DEFAULT_LAYERS);
    }

    public FlatDimension(String layers) {
        this.layers = layers;
    }

    protected void init() {
        this.biomeSource = new FixedBiomeSource(Biome.plains, 0.8, 0.4);
        this.id = 0;
    }

    public ChunkSource createRandomLevelSource() {
        return new FlatLevelSource(this.level, this.layers);
    }

    public boolean isValidSpawn(int x, int z) {
        return true;
    }
}
