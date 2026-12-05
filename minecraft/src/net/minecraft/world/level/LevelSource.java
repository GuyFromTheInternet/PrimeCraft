package net.minecraft.world.level;

import net.minecraft.world.level.biome.BiomeSource;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.entity.TileEntity;

public interface LevelSource {
    int getTile(int x, int y, int z);

    TileEntity getTileEntity(int x, int y, int z);

    float getBrightness(int x, int y, int z, int min);

    float getBrightness(int x, int y, int z);

    /**
     * The sky and block light at a block, packed as a {@link LightColor}, with at least {@code minBlock} block light.
     * Half slabs, farmland and stairs take the brightest light beside or above them, as their brightness does.
     */
    int getLightColor(int x, int y, int z, int minBlock);

    int getData(int x, int y, int z);

    Material getMaterial(int xx, int i, int zz);

    boolean isSolidRenderTile(int x, int i, int z);

    boolean isSolidTile(int x, int y, int z);

    BiomeSource getBiomeSource();

    /**
     * The colour grass takes at a column of the world, from its biome's temperature and downfall. A copy of the world
     * taken for building a chunk's meshes off the game thread answers from a cache instead: the world's own biome
     * source keeps its results in arrays of its own and must not be used from two threads.
     */
    default int getGrassColor(int x, int z) {
        BiomeSource source = this.getBiomeSource();
        source.getBiomeBlock(x, z, 1, 1);
        return GrassColor.get(source.temperatures[0], source.downfalls[0]);
    }

    /** The colour leaves take at a column of the world: see {@link #getGrassColor}. */
    default int getFoliageColor(int x, int z) {
        BiomeSource source = this.getBiomeSource();
        source.getBiomeBlock(x, z, 1, 1);
        return FoliageColor.get(source.temperatures[0], source.downfalls[0]);
    }
}
