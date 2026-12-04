package net.minecraft.world.level.tile;

import java.util.Random;
import net.minecraft.world.level.material.Material;

public class StoneTile extends Tile {
    public StoneTile(int id) {
        super(id, Material.stone);
    }

    public int getResource(int data, Random random) {
        return Tile.stoneBrick.id;
    }
}
