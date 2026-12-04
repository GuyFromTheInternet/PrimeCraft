package net.minecraft.world.level.tile;

import java.util.Random;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.material.Material;

public class LightGemTile extends Tile {
    public LightGemTile(int id, Material material) {
        super(id, material);
    }

    public int getResourceCount(Random random) {
        return 2 + random.nextInt(3);
    }

    public int getResource(int data, Random random) {
        return Item.yellowDust.id;
    }
}
