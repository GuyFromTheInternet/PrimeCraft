package net.minecraft.world.level;

import net.minecraft.world.level.biome.BiomeSource;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.entity.TileEntity;

public interface LevelSource {
    int getTile(int x, int y, int z);

    TileEntity getTileEntity(int x, int y, int z);

    float getBrightness(int x, int y, int z, int min);

    float getBrightness(int x, int y, int z);

    int getData(int x, int y, int z);

    Material getMaterial(int xx, int i, int zz);

    boolean isSolidRenderTile(int x, int i, int z);

    boolean isSolidTile(int x, int y, int z);

    BiomeSource getBiomeSource();
}
