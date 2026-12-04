package net.minecraft.world.level.dimension;

import net.minecraft.world.level.biome.Biome;
import net.minecraft.world.level.biome.FixedBiomeSource;
import net.minecraft.world.level.chunk.ChunkSource;
import net.minecraft.world.level.levelgen.SkyLevelSource;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.phys.Vec3;
import util.Mth;

public class SkyDimension extends Dimension {
    public void init() {
        this.biomeSource = new FixedBiomeSource(Biome.sky, 0.5, 0.0);
        this.id = 1;
    }

    public ChunkSource createRandomLevelSource() {
        return new SkyLevelSource(this.level, this.level.getSeed());
    }

    public float getTimeOfDay(long time, float a) {
        return 0.0F;
    }

    public float[] getSunriseColor(float td, float a) {
        return null;
    }

    public Vec3 getFogColor(float td, float a) {
        int col = 8421536;
        float br = Mth.cos(td * (float) Math.PI * 2.0F) * 2.0F + 0.5F;
        if (br < 0.0F) {
            br = 0.0F;
        }

        if (br > 1.0F) {
            br = 1.0F;
        }

        float r = (col >> 16 & 0xFF) / 255.0F;
        float g = (col >> 8 & 0xFF) / 255.0F;
        float b = (col & 0xFF) / 255.0F;
        r *= br * 0.94F + 0.06F;
        g *= br * 0.94F + 0.06F;
        b *= br * 0.91F + 0.09F;
        return Vec3.newTemp(r, g, b);
    }

    public boolean hasLowerSky() {
        return false;
    }

    public float getCloudHeight() {
        return 8.0F;
    }

    public boolean isValidSpawn(int x, int z) {
        int topTile = this.level.getTopTile(x, z);
        return topTile == 0 ? false : Tile.tiles[topTile].material.blocksMotion();
    }
}
