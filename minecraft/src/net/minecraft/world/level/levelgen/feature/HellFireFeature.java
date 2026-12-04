package net.minecraft.world.level.levelgen.feature;

import java.util.Random;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.Tile;

public class HellFireFeature extends Feature {
    public boolean place(Level level, Random random, int x, int y, int z) {
        for (int i = 0; i < 64; i++) {
            int x2 = x + random.nextInt(8) - random.nextInt(8);
            int y2 = y + random.nextInt(4) - random.nextInt(4);
            int z2 = z + random.nextInt(8) - random.nextInt(8);
            if (level.isEmptyTile(x2, y2, z2) && level.getTile(x2, y2 - 1, z2) == Tile.hellRock.id) {
                level.setTile(x2, y2, z2, Tile.fire.id);
            }
        }

        return true;
    }
}
