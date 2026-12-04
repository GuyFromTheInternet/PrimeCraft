package net.minecraft.world.level.tile;

import java.util.Random;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.entity.MobSpawnerTileEntity;
import net.minecraft.world.level.tile.entity.TileEntity;

public class MobSpawnerTile extends EntityTile {
    protected MobSpawnerTile(int id) {
        super(id, Material.stone);
    }

    protected TileEntity newTileEntity() {
        return new MobSpawnerTileEntity();
    }

    public int getResource(int data, Random random) {
        return 0;
    }

    public int getResourceCount(Random random) {
        return 0;
    }

    public boolean isSolidRender() {
        return false;
    }
}
