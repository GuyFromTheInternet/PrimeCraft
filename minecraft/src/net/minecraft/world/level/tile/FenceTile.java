package net.minecraft.world.level.tile;

import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.phys.AABB;

public class FenceTile extends Tile {
    public FenceTile(int id) {
        super(id, Material.wood);
    }

    public boolean mayPlace(Level level, int x, int y, int z) {
        if (level.getTile(x, y - 1, z) == this.id) {
            return true;
        } else {
            return !level.getMaterial(x, y - 1, z).isSolid() ? false : super.mayPlace(level, x, y, z);
        }
    }

    public AABB getAABB(Level level, int x, int y, int z) {
        return AABB.newTemp(x, y, z, x + 1, y + 1.5F, z + 1);
    }

    public boolean isSolidRender() {
        return false;
    }

    public boolean isCubeShaped() {
        return false;
    }

    public int getRenderShape() {
        return 11;
    }
}
