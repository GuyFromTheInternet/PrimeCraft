package net.minecraft.world.level.tile;

import java.util.Random;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.material.Material;

public class ClayTile extends Tile {
    public ClayTile(int id) {
        super(id, Material.clay);
    }

    public int getResource(int data, Random random) {
        return Item.clay.id;
    }

    public int getResourceCount(Random random) {
        return 4;
    }
}
