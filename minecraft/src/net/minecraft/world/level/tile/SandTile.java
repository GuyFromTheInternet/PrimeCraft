package net.minecraft.world.level.tile;

import java.util.Random;
import net.minecraft.world.entity.item.FallingTile;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.Material;

public class SandTile extends Tile {
    public static boolean instaFall = false;

    public SandTile(int type) {
        super(type, Material.sand);
    }

    public void onPlace(Level level, int x, int y, int z) {
        level.addToTickNextTick(x, y, z, this.id, this.getTickDelay());
    }

    public void neighborChanged(Level level, int x, int y, int z, int type) {
        level.addToTickNextTick(x, y, z, this.id, this.getTickDelay());
    }

    public void tick(Level level, int x, int y, int z, Random random) {
        this.checkSlide(level, x, y, z);
    }

    private void checkSlide(Level level, int x, int y, int z) {
        int x2 = x;
        int y2 = y;
        int z2 = z;
        if (isFree(level, x2, y2 - 1, z2) && y2 >= 0) {
            byte r = 32;
            if (!instaFall && level.hasChunksAt(x - r, y - r, z - r, x + r, y + r, z + r)) {
                FallingTile e = new FallingTile(level, x + 0.5F, y + 0.5F, z + 0.5F, this.id);
                level.addEntity(e);
                // The block goes in the same tick its falling entity comes, so the two are never drawn at once.
                level.setTile(x, y, z, 0);
            } else {
                level.setTile(x, y, z, 0);

                while (isFree(level, x, y - 1, z) && y > 0) {
                    y--;
                }

                if (y > 0) {
                    level.setTile(x, y, z, this.id);
                }
            }
        }
    }

    public int getTickDelay() {
        return 3;
    }

    public static boolean isFree(Level level, int x, int y, int z) {
        int t = level.getTile(x, y, z);
        if (t == 0) {
            return true;
        }

        if (t == Tile.fire.id) {
            return true;
        }

        Material material = Tile.tiles[t].material;
        return material == Material.water ? true : material == Material.lava;
    }
}
