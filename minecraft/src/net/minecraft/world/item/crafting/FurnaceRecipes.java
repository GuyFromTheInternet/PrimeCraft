package net.minecraft.world.item.crafting;

import java.util.HashMap;
import java.util.Map;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.tile.Tile;

public class FurnaceRecipes {
    private static final FurnaceRecipes instance = new FurnaceRecipes();
    private Map<Integer, ItemInstance> recipies = new HashMap<>();

    public static final FurnaceRecipes getInstance() {
        return instance;
    }

    private FurnaceRecipes() {
        this.addFurnaceRecipy(Tile.ironOre.id, new ItemInstance(Item.ironIngot));
        this.addFurnaceRecipy(Tile.goldOre.id, new ItemInstance(Item.goldIngot));
        this.addFurnaceRecipy(Tile.emeraldOre.id, new ItemInstance(Item.emerald));
        this.addFurnaceRecipy(Tile.sand.id, new ItemInstance(Tile.glass));
        this.addFurnaceRecipy(Item.porkChop_raw.id, new ItemInstance(Item.porkChop_cooked));
        this.addFurnaceRecipy(Item.fish_raw.id, new ItemInstance(Item.fish_cooked));
        this.addFurnaceRecipy(Tile.stoneBrick.id, new ItemInstance(Tile.rock));
        this.addFurnaceRecipy(Item.clay.id, new ItemInstance(Item.brick));
        this.addFurnaceRecipy(Tile.cactus.id, new ItemInstance(Item.dye_powder, 1, 2));
        this.addFurnaceRecipy(Tile.treeTrunk.id, new ItemInstance(Item.coal, 1, 1));
    }

    public void addFurnaceRecipy(int itemId, ItemInstance item) {
        this.recipies.put(itemId, item);
    }

    public ItemInstance getResult(int itemId) {
        return this.recipies.get(itemId);
    }

    public Map<Integer, ItemInstance> getRecipes() {
        return this.recipies;
    }
}
