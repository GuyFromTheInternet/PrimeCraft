package net.minecraft.world.level.levelgen.feature;

import java.util.Random;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.Tile;

public class HellPortalFeature extends Feature {
    public boolean place(Level level, Random random, int x, int y, int z) {
        if (!level.isEmptyTile(x, y, z)) {
            return false;
        }

        if (level.getTile(x, y + 1, z) != Tile.hellRock.id) {
            return false;
        }

        level.setTile(x, y, z, Tile.lightGem.id);

        for (int i = 0; i < 1500; i++) {
            int xt = x + random.nextInt(8) - random.nextInt(8);
            int yt = y - random.nextInt(12);
            int zt = z + random.nextInt(8) - random.nextInt(8);
            if (level.getTile(xt, yt, zt) == 0) {
                int count = 0;

                for (int j = 0; j < 6; j++) {
                    int tile = 0;
                    if (j == 0) {
                        tile = level.getTile(xt - 1, yt, zt);
                    }

                    if (j == 1) {
                        tile = level.getTile(xt + 1, yt, zt);
                    }

                    if (j == 2) {
                        tile = level.getTile(xt, yt - 1, zt);
                    }

                    if (j == 3) {
                        tile = level.getTile(xt, yt + 1, zt);
                    }

                    if (j == 4) {
                        tile = level.getTile(xt, yt, zt - 1);
                    }

                    if (j == 5) {
                        tile = level.getTile(xt, yt, zt + 1);
                    }

                    if (tile == Tile.lightGem.id) {
                        count++;
                    }
                }

                if (count == 1) {
                    level.setTile(xt, yt, zt, Tile.lightGem.id);
                }
            }
        }

        return true;
    }
}
