package net.minecraft.world.level.tile;

import java.util.Random;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.phys.AABB;

public class ReedTile extends Tile {
    protected ReedTile(int id) {
        super(id, Material.plant);
        float ss = 0.375F;
        this.setShape(0.5F - ss, 0.0F, 0.5F - ss, 0.5F + ss, 1.0F, 0.5F + ss);
        this.setTicking(true);
    }

    public void tick(Level level, int x, int y, int z, Random random) {
        if (level.isEmptyTile(x, y + 1, z)) {
            int height = 1;

            while (level.getTile(x, y - height, z) == this.id) {
                height++;
            }

            if (height < 3) {
                int age = level.getData(x, y, z);
                if (age == 15) {
                    level.setTile(x, y + 1, z, this.id);
                    level.setData(x, y, z, 0);
                } else {
                    level.setData(x, y, z, age + 1);
                }
            }
        }
    }

    public boolean mayPlace(Level level, int x, int y, int z) {
        int below = level.getTile(x, y - 1, z);
        if (below == this.id) {
            return true;
        } else if (below != Tile.grass.id && below != Tile.dirt.id) {
            return false;
        } else if (level.getMaterial(x - 1, y - 1, z) == Material.water) {
            return true;
        } else if (level.getMaterial(x + 1, y - 1, z) == Material.water) {
            return true;
        } else {
            return level.getMaterial(x, y - 1, z - 1) == Material.water ? true : level.getMaterial(x, y - 1, z + 1) == Material.water;
        }
    }

    public void neighborChanged(Level level, int x, int y, int z, int type) {
        this.checkAlive(level, x, y, z);
    }

    protected final void checkAlive(Level level, int x, int y, int z) {
        if (!this.canSurvive(level, x, y, z)) {
            this.spawnResources(level, x, y, z, level.getData(x, y, z));
            level.setTile(x, y, z, 0);
        }
    }

    public boolean canSurvive(Level level, int x, int y, int z) {
        return this.mayPlace(level, x, y, z);
    }

    public AABB getAABB(Level level, int x, int y, int z) {
        return null;
    }

    public int getResource(int data, Random random) {
        return Item.reeds.id;
    }

    public boolean isSolidRender() {
        return false;
    }

    public boolean isCubeShaped() {
        return false;
    }

    public int getRenderShape() {
        return 1;
    }
}
