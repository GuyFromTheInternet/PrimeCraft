package net.minecraft.world.item.crafting;

import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.tile.Tile;

public class WeaponRecipies {
    private String[][] shapes = new String[][]{{"X", "X", "#"}};
    private Object[][] map = new Object[][]{
        {Tile.wood, Tile.stoneBrick, Item.ironIngot, Item.emerald, Item.goldIngot},
        {Item.sword_wood, Item.sword_stone, Item.sword_iron, Item.sword_emerald, Item.sword_gold}
    };

    public void addRecipes(Recipes r) {
        for (int m = 0; m < this.map[0].length; m++) {
            Object material = this.map[0][m];

            for (int t = 0; t < this.map.length - 1; t++) {
                Item target = (Item)this.map[t + 1][m];
                r.addShapedRecipy(new ItemInstance(target), this.shapes[t], '#', Item.stick, 'X', material);
            }
        }

        r.addShapedRecipy(new ItemInstance(Item.bow, 1), " #X", "# X", " #X", 'X', Item.string, '#', Item.stick);
        r.addShapedRecipy(new ItemInstance(Item.arrow, 4), "X", "#", "Y", 'Y', Item.feather, 'X', Item.flint, '#', Item.stick);
    }
}
