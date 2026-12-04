package net.minecraft.world.level.tile;

import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.entity.TileEntity;

public abstract class EntityTile extends Tile {
    protected EntityTile(int id, Material material) {
        super(id, material);
        isEntityTile[id] = true;
    }

    public void onPlace(Level level, int x, int y, int z) {
        super.onPlace(level, x, y, z);
        level.setTileEntity(x, y, z, this.newTileEntity());
    }

    public void onRemove(Level level, int x, int y, int z) {
        super.onRemove(level, x, y, z);
        level.removeTileEntity(x, y, z);
    }

    protected abstract TileEntity newTileEntity();

    /** A new block entity of the kind placing this block makes, or null for blocks that make theirs some other way. */
    public TileEntity createTileEntity() {
        return this.newTileEntity();
    }
}
