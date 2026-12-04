package net.minecraft.world.level.tile;

import java.util.Random;
import net.minecraft.world.level.Level;

public class Mushroom extends Bush {
    protected Mushroom(int id) {
        super(id);
        float ss = 0.2F;
        this.setShape(0.5F - ss, 0.0F, 0.5F - ss, 0.5F + ss, ss * 2.0F, 0.5F + ss);
        this.setTicking(true);
    }

    public void tick(Level level, int x, int y, int z, Random random) {
        if (random.nextInt(100) == 0) {
            int x2 = x + random.nextInt(3) - 1;
            int y2 = y + random.nextInt(2) - random.nextInt(2);
            int z2 = z + random.nextInt(3) - 1;
            if (level.isEmptyTile(x2, y2, z2) && this.canSurvive(level, x2, y2, z2)) {
                x += random.nextInt(3) - 1;
                z += random.nextInt(3) - 1;
                if (level.isEmptyTile(x2, y2, z2) && this.canSurvive(level, x2, y2, z2)) {
                    level.setTile(x2, y2, z2, this.id);
                }
            }
        }
    }

    protected boolean mayPlaceOn(int tile) {
        return Tile.solid[tile];
    }

    public boolean canSurvive(Level level, int x, int y, int z) {
        return y >= 0 && y < 128 ? level.getUndarkenedRawBrightness(x, y, z) < 13 && this.mayPlaceOn(level.getTile(x, y - 1, z)) : false;
    }
}
