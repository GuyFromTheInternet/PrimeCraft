package net.minecraft.world.level.tile;

import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.Material;

public class Sponge extends Tile {
    protected Sponge(int id) {
        super(id, Material.sponge);
    }

    public void onPlace(Level level, int x, int y, int z) {
        byte r = 2;

        for (int i = x - r; i <= x + r; i++) {
            for (int xx = y - r; xx <= y + r; xx++) {
                for (int zz = z - r; zz <= z + r; zz++) {
                    if (level.getMaterial(i, xx, zz) == Material.water) {
                    }
                }
            }
        }
    }

    public void onRemove(Level level, int x, int y, int z) {
        byte r = 2;

        for (int xx = x - r; xx <= x + r; xx++) {
            for (int yy = y - r; yy <= y + r; yy++) {
                for (int zz = z - r; zz <= z + r; zz++) {
                    level.updateNeighborsAt(xx, yy, zz, level.getTile(xx, yy, zz));
                }
            }
        }
    }
}
