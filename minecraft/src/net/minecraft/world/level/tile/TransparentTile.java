package net.minecraft.world.level.tile;

import net.minecraft.world.level.LevelSource;
import net.minecraft.world.level.material.Material;

public class TransparentTile extends Tile {
    protected boolean allowSame;

    protected TransparentTile(int id, Material material, boolean allowSame) {
        super(id, material);
        this.allowSame = allowSame;
    }

    public boolean isSolidRender() {
        return false;
    }

    public boolean shouldRenderFace(LevelSource level, int x, int y, int z, int face) {
        int id = level.getTile(x, y, z);
        return !this.allowSame && id == this.id ? false : super.shouldRenderFace(level, x, y, z, face);
    }
}
