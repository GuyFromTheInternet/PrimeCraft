package net.minecraft.world.level.tile;

import java.util.Random;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.material.Material;

public class OreTile extends Tile {
    public OreTile(int id) {
        super(id, Material.stone);
    }

    public int getResource(int data, Random random) {
        if (this.id == Tile.coalOre.id) {
            return Item.coal.id;
        } else if (this.id == Tile.emeraldOre.id) {
            return Item.emerald.id;
        } else {
            return this.id == Tile.lapisOre.id ? Item.dye_powder.id : this.id;
        }
    }

    public int getResourceCount(Random random) {
        return this.id == Tile.lapisOre.id ? 4 + random.nextInt(5) : 1;
    }

    protected int getSpawnResourcesAuxValue(int data) {
        return this.id == Tile.lapisOre.id ? 4 : 0;
    }
}
