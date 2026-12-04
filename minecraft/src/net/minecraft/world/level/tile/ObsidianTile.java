package net.minecraft.world.level.tile;

import java.util.Random;

public class ObsidianTile extends StoneTile {
    public ObsidianTile(int id) {
        super(id);
    }

    public int getResourceCount(Random random) {
        return 1;
    }

    public int getResource(int data, Random random) {
        return Tile.obsidian.id;
    }
}
