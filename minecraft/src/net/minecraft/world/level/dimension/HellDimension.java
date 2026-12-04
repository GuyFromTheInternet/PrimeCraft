package net.minecraft.world.level.dimension;

import net.minecraft.world.level.biome.Biome;
import net.minecraft.world.level.biome.FixedBiomeSource;
import net.minecraft.world.level.chunk.ChunkSource;
import net.minecraft.world.level.levelgen.HellRandomLevelSource;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.phys.Vec3;

public class HellDimension extends Dimension {
    public void init() {
        this.biomeSource = new FixedBiomeSource(Biome.hell, 1.0, 0.0);
        this.foggy = true;
        this.ultraWarm = true;
        this.hasCeiling = true;
        this.id = -1;
    }

    public Vec3 getFogColor(float td, float a) {
        return Vec3.newTemp(0.2F, 0.03F, 0.03F);
    }

    protected void updateLightRamp() {
        float ambientLight = 0.1F;

        for (int i = 0; i <= 15; i++) {
            float v = 1.0F - i / 15.0F;
            this.brightnessRamp[i] = (1.0F - v) / (v * 3.0F + 1.0F) * (1.0F - ambientLight) + ambientLight;
        }
    }

    public ChunkSource createRandomLevelSource() {
        return new HellRandomLevelSource(this.level, this.level.getSeed());
    }

    public boolean isValidSpawn(int x, int z) {
        int topTile = this.level.getTopTile(x, z);
        if (topTile == Tile.unbreakable.id) {
            return false;
        } else {
            return topTile == 0 ? false : Tile.solid[topTile];
        }
    }

    public float getTimeOfDay(long time, float a) {
        return 0.5F;
    }

    public boolean mayRespawn() {
        return false;
    }
}
