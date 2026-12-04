package net.minecraft.world.level.tile;

import java.util.Random;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.phys.AABB;

public class LadderTile extends Tile {
    protected LadderTile(int id) {
        super(id, Material.decoration);
    }

    public AABB getAABB(Level level, int x, int y, int z) {
        int dir = level.getData(x, y, z);
        float r = 0.125F;
        if (dir == 2) {
            this.setShape(0.0F, 0.0F, 1.0F - r, 1.0F, 1.0F, 1.0F);
        }

        if (dir == 3) {
            this.setShape(0.0F, 0.0F, 0.0F, 1.0F, 1.0F, r);
        }

        if (dir == 4) {
            this.setShape(1.0F - r, 0.0F, 0.0F, 1.0F, 1.0F, 1.0F);
        }

        if (dir == 5) {
            this.setShape(0.0F, 0.0F, 0.0F, r, 1.0F, 1.0F);
        }

        return super.getAABB(level, x, y, z);
    }

    public AABB getTileAABB(Level level, int x, int y, int z) {
        int dir = level.getData(x, y, z);
        float r = 0.125F;
        if (dir == 2) {
            this.setShape(0.0F, 0.0F, 1.0F - r, 1.0F, 1.0F, 1.0F);
        }

        if (dir == 3) {
            this.setShape(0.0F, 0.0F, 0.0F, 1.0F, 1.0F, r);
        }

        if (dir == 4) {
            this.setShape(1.0F - r, 0.0F, 0.0F, 1.0F, 1.0F, 1.0F);
        }

        if (dir == 5) {
            this.setShape(0.0F, 0.0F, 0.0F, r, 1.0F, 1.0F);
        }

        return super.getTileAABB(level, x, y, z);
    }

    public boolean isSolidRender() {
        return false;
    }

    public boolean isCubeShaped() {
        return false;
    }

    public int getRenderShape() {
        return 8;
    }

    public boolean mayPlace(Level level, int x, int y, int z) {
        if (level.isSolidTile(x - 1, y, z)) {
            return true;
        } else if (level.isSolidTile(x + 1, y, z)) {
            return true;
        } else {
            return level.isSolidTile(x, y, z - 1) ? true : level.isSolidTile(x, y, z + 1);
        }
    }

    public void setPlacedOnFace(Level level, int x, int y, int z, int face) {
        int dir = level.getData(x, y, z);
        if ((dir == 0 || face == 2) && level.isSolidTile(x, y, z + 1)) {
            dir = 2;
        }

        if ((dir == 0 || face == 3) && level.isSolidTile(x, y, z - 1)) {
            dir = 3;
        }

        if ((dir == 0 || face == 4) && level.isSolidTile(x + 1, y, z)) {
            dir = 4;
        }

        if ((dir == 0 || face == 5) && level.isSolidTile(x - 1, y, z)) {
            dir = 5;
        }

        level.setData(x, y, z, dir);
    }

    public void neighborChanged(Level level, int x, int y, int z, int type) {
        int face = level.getData(x, y, z);
        boolean ok = false;
        if (face == 2 && level.isSolidTile(x, y, z + 1)) {
            ok = true;
        }

        if (face == 3 && level.isSolidTile(x, y, z - 1)) {
            ok = true;
        }

        if (face == 4 && level.isSolidTile(x + 1, y, z)) {
            ok = true;
        }

        if (face == 5 && level.isSolidTile(x - 1, y, z)) {
            ok = true;
        }

        if (!ok) {
            this.spawnResources(level, x, y, z, face);
            level.setTile(x, y, z, 0);
        }

        super.neighborChanged(level, x, y, z, type);
    }

    public int getResourceCount(Random random) {
        return 1;
    }
}
