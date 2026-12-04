package net.minecraft.world.level.tile;

import java.util.Random;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LightLayer;
import net.minecraft.world.level.material.Material;

public class SnowTile extends Tile {
    protected SnowTile(int id) {
        super(id, Material.snow);
        this.setTicking(true);
    }

    public int getResource(int data, Random random) {
        return Item.snowBall.id;
    }

    public int getResourceCount(Random random) {
        return 4;
    }

    public void tick(Level level, int x, int y, int z, Random random) {
        if (level.getBrightness(LightLayer.Block, x, y, z) > 11) {
            this.spawnResources(level, x, y, z, level.getData(x, y, z));
            level.setTile(x, y, z, 0);
        }
    }
}
