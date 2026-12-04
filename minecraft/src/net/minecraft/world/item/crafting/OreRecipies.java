package net.minecraft.world.item.crafting;

import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.tile.Tile;

public class OreRecipies {
    private Object[][] map = new Object[][]{
        {Tile.goldBlock, new ItemInstance(Item.goldIngot, 9)},
        {Tile.ironBlock, new ItemInstance(Item.ironIngot, 9)},
        {Tile.emeraldBlock, new ItemInstance(Item.emerald, 9)},
        {Tile.lapisBlock, new ItemInstance(Item.dye_powder, 9, 4)}
    };

    public void addRecipes(Recipes r) {
        for (int i = 0; i < this.map.length; i++) {
            Tile tt = (Tile)this.map[i][0];
            ItemInstance material = (ItemInstance)this.map[i][1];
            r.addShapedRecipy(new ItemInstance(tt), "###", "###", "###", '#', material);
            r.addShapedRecipy(material, "#", '#', tt);
        }
    }
}
