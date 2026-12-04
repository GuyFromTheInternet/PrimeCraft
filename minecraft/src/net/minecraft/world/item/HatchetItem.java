package net.minecraft.world.item;

import net.minecraft.world.level.tile.Tile;

public class HatchetItem extends DiggerItem {
    private static Tile[] diggables = new Tile[]{Tile.wood, Tile.bookshelf, Tile.treeTrunk, Tile.chest};

    protected HatchetItem(int id, Item.Tier tier) {
        super(id, 3, tier, diggables);
    }
}
