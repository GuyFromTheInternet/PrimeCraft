package net.minecraft.world.level.tile;

import java.util.Random;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.phys.AABB;

public class WebTile extends Tile {
    public WebTile(int id) {
        super(id, Material.web);
    }

    public void entityInside(Level level, int x, int y, int z, Entity entity) {
        entity.hovered = true;
    }

    public boolean isSolidRender() {
        return false;
    }

    public AABB getAABB(Level level, int x, int y, int z) {
        return null;
    }

    public int getRenderShape() {
        return 1;
    }

    public boolean isCubeShaped() {
        return false;
    }

    public int getResource(int data, Random random) {
        return Item.string.id;
    }
}
