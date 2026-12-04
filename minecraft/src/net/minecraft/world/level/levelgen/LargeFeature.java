package net.minecraft.world.level.levelgen;

import java.util.Random;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.chunk.ChunkSource;

public class LargeFeature {
    protected int radius = 8;
    protected Random random = new Random();

    public void apply(ChunkSource chunkSource, Level level, int xOffs, int zOffs, byte[] blocks) {
        int r = this.radius;
        this.random.setSeed(level.getSeed());
        long xScale = this.random.nextLong() / 2L * 2L + 1L;
        long zScale = this.random.nextLong() / 2L * 2L + 1L;

        for (int x = xOffs - r; x <= xOffs + r; x++) {
            for (int z = zOffs - r; z <= zOffs + r; z++) {
                this.random.setSeed(x * xScale + z * zScale ^ level.getSeed());
                this.addFeature(level, x, z, xOffs, zOffs, blocks);
            }
        }
    }

    protected void addFeature(Level level, int x, int z, int xOffs, int zOffs, byte[] blocks) {
    }
}
