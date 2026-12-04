package net.minecraft.world.item;

import net.minecraft.world.level.tile.Tile;

public class ShovelItem extends DiggerItem {
    private static Tile[] diggables = new Tile[]{Tile.grass, Tile.dirt, Tile.sand, Tile.gravel, Tile.topSnow, Tile.snow, Tile.clay, Tile.farmland};

    public ShovelItem(int id, Item.Tier tier) {
        super(id, 1, tier, diggables);
    }

    public boolean canDestroySpecial(Tile tile) {
        return tile == Tile.topSnow ? true : tile == Tile.snow;
    }
}
