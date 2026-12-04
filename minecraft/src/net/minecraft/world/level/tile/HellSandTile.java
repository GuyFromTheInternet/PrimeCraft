package net.minecraft.world.level.tile;

import net.minecraft.world.entity.Entity;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.phys.AABB;

public class HellSandTile extends Tile {
    public HellSandTile(int id) {
        super(id, Material.sand);
    }

    public AABB getAABB(Level level, int x, int y, int z) {
        float r = 0.125F;
        return AABB.newTemp(x, y, z, x + 1, y + 1 - r, z + 1);
    }

    public void entityInside(Level level, int x, int y, int z, Entity entity) {
        entity.xd *= 0.4;
        entity.zd *= 0.4;
    }
}
