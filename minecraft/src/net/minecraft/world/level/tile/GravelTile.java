package net.minecraft.world.level.tile;

import java.util.Random;
import net.minecraft.world.item.Item;

public class GravelTile extends SandTile {
    public GravelTile(int type) {
        super(type);
    }

    public int getResource(int data, Random random) {
        return random.nextInt(10) == 0 ? Item.flint.id : this.id;
    }
}
