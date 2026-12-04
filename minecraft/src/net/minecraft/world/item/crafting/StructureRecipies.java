package net.minecraft.world.item.crafting;

import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.tile.Tile;

public class StructureRecipies {
    public void addRecipes(Recipes r) {
        r.addShapedRecipy(new ItemInstance(Tile.chest), "###", "# #", "###", '#', Tile.wood);
        r.addShapedRecipy(new ItemInstance(Tile.furnace), "###", "# #", "###", '#', Tile.stoneBrick);
        r.addShapedRecipy(new ItemInstance(Tile.workBench), "##", "##", '#', Tile.wood);
        r.addShapedRecipy(new ItemInstance(Tile.sandStone), "##", "##", '#', Tile.sand);
    }
}
