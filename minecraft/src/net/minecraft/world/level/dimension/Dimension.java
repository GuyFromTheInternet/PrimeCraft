package net.minecraft.world.level.dimension;

import net.minecraft.world.level.Level;
import net.minecraft.world.level.biome.BiomeSource;
import net.minecraft.world.level.chunk.ChunkSource;
import net.minecraft.world.level.levelgen.RandomLevelSource;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.phys.Vec3;
import util.Mth;

public abstract class Dimension {
    public Level level;
    public BiomeSource biomeSource;
    public boolean foggy = false;
    public boolean ultraWarm = false;
    public boolean hasCeiling = false;
    public float[] brightnessRamp = new float[16];
    public int id = 0;
    private float[] sunriseCol = new float[4];

    public final void init(Level level) {
        this.level = level;
        this.init();
        this.updateLightRamp();
    }

    protected void updateLightRamp() {
        float ambientLight = 0.05F;

        for (int i = 0; i <= 15; i++) {
            float v = 1.0F - i / 15.0F;
            this.brightnessRamp[i] = (1.0F - v) / (v * 3.0F + 1.0F) * (1.0F - ambientLight) + ambientLight;
        }
    }

    protected void init() {
        this.biomeSource = new BiomeSource(this.level);
    }

    public ChunkSource createRandomLevelSource() {
        return new RandomLevelSource(this.level, this.level.getSeed());
    }

    public boolean isValidSpawn(int x, int z) {
        int topTile = this.level.getTopTile(x, z);
        return topTile == Tile.sand.id;
    }

    public float getTimeOfDay(long time, float a) {
        int dayStep = (int)(time % 24000L);
        float td = (dayStep + a) / 24000.0F - 0.25F;
        if (td < 0.0F) {
            td++;
        }

        if (td > 1.0F) {
            td--;
        }

        float tdo = td;
        td = 1.0F - (float)((Math.cos(td * Math.PI) + 1.0) / 2.0);
        return tdo + (td - tdo) / 3.0F;
    }

    public float[] getSunriseColor(float td, float a) {
        float span = 0.4F;
        float tt = Mth.cos(td * (float) Math.PI * 2.0F) - 0.0F;
        float mid = -0.0F;
        if (tt >= mid - span && tt <= mid + span) {
            float aa = (tt - mid) / span * 0.5F + 0.5F;
            float mix = 1.0F - (1.0F - Mth.sin(aa * (float) Math.PI)) * 0.99F;
            mix *= mix;
            this.sunriseCol[0] = aa * 0.3F + 0.7F;
            this.sunriseCol[1] = aa * aa * 0.7F + 0.2F;
            this.sunriseCol[2] = aa * aa * 0.0F + 0.2F;
            this.sunriseCol[3] = mix;
            return this.sunriseCol;
        } else {
            return null;
        }
    }

    public Vec3 getFogColor(float td, float a) {
        float br = Mth.cos(td * (float) Math.PI * 2.0F) * 2.0F + 0.5F;
        if (br < 0.0F) {
            br = 0.0F;
        }

        if (br > 1.0F) {
            br = 1.0F;
        }

        float r = 0.7529412F;
        float g = 0.84705883F;
        float b = 1.0F;
        r *= br * 0.94F + 0.06F;
        g *= br * 0.94F + 0.06F;
        b *= br * 0.91F + 0.09F;
        return Vec3.newTemp(r, g, b);
    }

    public boolean mayRespawn() {
        return true;
    }

    public static Dimension getNew(int id) {
        if (id == -1) {
            return new HellDimension();
        } else if (id == 0) {
            return new NormalDimension();
        } else {
            return id == 1 ? new SkyDimension() : null;
        }
    }

    public float getCloudHeight() {
        return 108.0F;
    }

    public boolean hasLowerSky() {
        return true;
    }
}
