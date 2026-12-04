package net.minecraft.world.level.levelgen.feature;

import java.util.Random;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.Bush;
import net.minecraft.world.level.tile.Tile;

public class DeadBushFeature extends Feature {
    private int tile;

    public DeadBushFeature(int tile) {
        this.tile = tile;
    }

    public boolean place(Level level, Random random, int x, int y, int z) {
        int t = 0;

        while (((t = level.getTile(x, y, z)) == 0 || t == Tile.leaves.id) && y > 0) {
            y--;
        }

        for (int i = 0; i < 4; i++) {
            int x2 = x + random.nextInt(8) - random.nextInt(8);
            int y2 = y + random.nextInt(4) - random.nextInt(4);
            int z2 = z + random.nextInt(8) - random.nextInt(8);
            if (level.isEmptyTile(x2, y2, z2) && ((Bush)Tile.tiles[this.tile]).canSurvive(level, x2, y2, z2)) {
                level.setTileNoUpdate(x2, y2, z2, this.tile);
            }
        }

        return true;
    }
}
