package net.minecraft.world.item.crafting;

import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.HashMap;
import java.util.List;
import net.minecraft.world.inventory.CraftingContainer;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.tile.Tile;

public class Recipes {
    private static final Recipes instance = new Recipes();
    private List<Recipy> recipies = new ArrayList<>();

    public static final Recipes getInstance() {
        return instance;
    }

    private Recipes() {
        new ToolRecipies().addRecipes(this);
        new WeaponRecipies().addRecipes(this);
        new OreRecipies().addRecipes(this);
        new FoodRecipies().addRecipes(this);
        new StructureRecipies().addRecipes(this);
        new ArmorRecipes().addRecipes(this);
        new ClothDyeRecipes().addRecipes(this);
        this.addShapedRecipy(new ItemInstance(Item.paper, 3), "###", '#', Item.reeds);
        this.addShapedRecipy(new ItemInstance(Item.book, 1), "#", "#", "#", '#', Item.paper);
        this.addShapedRecipy(new ItemInstance(Tile.fence, 2), "###", "###", '#', Item.stick);
        this.addShapedRecipy(new ItemInstance(Tile.recordPlayer, 1), "###", "#X#", "###", '#', Tile.wood, 'X', Item.emerald);
        this.addShapedRecipy(new ItemInstance(Tile.musicBlock, 1), "###", "#X#", "###", '#', Tile.wood, 'X', Item.redStone);
        this.addShapedRecipy(new ItemInstance(Tile.bookshelf, 1), "###", "XXX", "###", '#', Tile.wood, 'X', Item.book);
        this.addShapedRecipy(new ItemInstance(Tile.snow, 1), "##", "##", '#', Item.snowBall);
        this.addShapedRecipy(new ItemInstance(Tile.clay, 1), "##", "##", '#', Item.clay);
        this.addShapedRecipy(new ItemInstance(Tile.redBrick, 1), "##", "##", '#', Item.brick);
        this.addShapedRecipy(new ItemInstance(Tile.lightGem, 1), "##", "##", '#', Item.yellowDust);
        this.addShapedRecipy(new ItemInstance(Tile.cloth, 1), "##", "##", '#', Item.string);
        this.addShapedRecipy(new ItemInstance(Tile.tnt, 1), "X#X", "#X#", "X#X", 'X', Item.sulphur, '#', Tile.sand);
        this.addShapedRecipy(new ItemInstance(Tile.stoneSlabHalf, 3, 3), "###", '#', Tile.stoneBrick);
        this.addShapedRecipy(new ItemInstance(Tile.stoneSlabHalf, 3, 0), "###", '#', Tile.rock);
        this.addShapedRecipy(new ItemInstance(Tile.stoneSlabHalf, 3, 1), "###", '#', Tile.sandStone);
        this.addShapedRecipy(new ItemInstance(Tile.stoneSlabHalf, 3, 2), "###", '#', Tile.wood);
        this.addShapedRecipy(new ItemInstance(Tile.ladder, 2), "# #", "###", "# #", '#', Item.stick);
        this.addShapedRecipy(new ItemInstance(Item.door_wood, 1), "##", "##", "##", '#', Tile.wood);
        this.addShapedRecipy(new ItemInstance(Tile.trapdoor, 2), "###", "###", '#', Tile.wood);
        this.addShapedRecipy(new ItemInstance(Item.door_iron, 1), "##", "##", "##", '#', Item.ironIngot);
        this.addShapedRecipy(new ItemInstance(Item.sign, 1), "###", "###", " X ", '#', Tile.wood, 'X', Item.stick);
        this.addShapedRecipy(new ItemInstance(Item.cake, 1), "AAA", "BEB", "CCC", 'A', Item.milk, 'B', Item.sugar, 'C', Item.wheat, 'E', Item.egg);
        this.addShapedRecipy(new ItemInstance(Item.sugar, 1), "#", '#', Item.reeds);
        this.addShapedRecipy(new ItemInstance(Tile.wood, 4), "#", '#', Tile.treeTrunk);
        this.addShapedRecipy(new ItemInstance(Item.stick, 4), "#", "#", '#', Tile.wood);
        this.addShapedRecipy(new ItemInstance(Tile.torch, 4), "X", "#", 'X', Item.coal, '#', Item.stick);
        this.addShapedRecipy(new ItemInstance(Tile.torch, 4), "X", "#", 'X', new ItemInstance(Item.coal, 1, 1), '#', Item.stick);
        this.addShapedRecipy(new ItemInstance(Item.bowl, 4), "# #", " # ", '#', Tile.wood);
        this.addShapedRecipy(new ItemInstance(Tile.rail, 16), "X X", "X#X", "X X", 'X', Item.ironIngot, '#', Item.stick);
        this.addShapedRecipy(new ItemInstance(Tile.goldenRail, 6), "X X", "X#X", "XRX", 'X', Item.goldIngot, 'R', Item.redStone, '#', Item.stick);
        this.addShapedRecipy(
            new ItemInstance(Tile.detectorRail, 6), "X X", "X#X", "XRX", 'X', Item.ironIngot, 'R', Item.redStone, '#', Tile.pressurePlate_stone
        );
        this.addShapedRecipy(new ItemInstance(Item.minecart, 1), "# #", "###", '#', Item.ironIngot);
        this.addShapedRecipy(new ItemInstance(Tile.litPumpkin, 1), "A", "B", 'A', Tile.pumpkin, 'B', Tile.torch);
        this.addShapedRecipy(new ItemInstance(Item.minecart_chest, 1), "A", "B", 'A', Tile.chest, 'B', Item.minecart);
        this.addShapedRecipy(new ItemInstance(Item.minecart_furnace, 1), "A", "B", 'A', Tile.furnace, 'B', Item.minecart);
        this.addShapedRecipy(new ItemInstance(Item.boat, 1), "# #", "###", '#', Tile.wood);
        this.addShapedRecipy(new ItemInstance(Item.bucket_empty, 1), "# #", " # ", '#', Item.ironIngot);
        this.addShapedRecipy(new ItemInstance(Item.flintAndSteel, 1), "A ", " B", 'A', Item.ironIngot, 'B', Item.flint);
        this.addShapedRecipy(new ItemInstance(Item.bread, 1), "###", '#', Item.wheat);
        this.addShapedRecipy(new ItemInstance(Tile.stairs_wood, 4), "#  ", "## ", "###", '#', Tile.wood);
        this.addShapedRecipy(new ItemInstance(Item.fishingRod, 1), "  #", " #X", "# X", '#', Item.stick, 'X', Item.string);
        this.addShapedRecipy(new ItemInstance(Tile.stairs_stone, 4), "#  ", "## ", "###", '#', Tile.stoneBrick);
        this.addShapedRecipy(new ItemInstance(Item.painting, 1), "###", "#X#", "###", '#', Item.stick, 'X', Tile.cloth);
        this.addShapedRecipy(new ItemInstance(Item.apple_gold, 1), "###", "#X#", "###", '#', Tile.goldBlock, 'X', Item.apple);
        this.addShapedRecipy(new ItemInstance(Tile.lever, 1), "X", "#", '#', Tile.stoneBrick, 'X', Item.stick);
        this.addShapedRecipy(new ItemInstance(Tile.notGate_on, 1), "X", "#", '#', Item.stick, 'X', Item.redStone);
        this.addShapedRecipy(new ItemInstance(Item.diode, 1), "#X#", "III", '#', Tile.notGate_on, 'X', Item.redStone, 'I', Tile.rock);
        this.addShapedRecipy(new ItemInstance(Item.clock, 1), " # ", "#X#", " # ", '#', Item.goldIngot, 'X', Item.redStone);
        this.addShapedRecipy(new ItemInstance(Item.compass, 1), " # ", "#X#", " # ", '#', Item.ironIngot, 'X', Item.redStone);
        this.addShapedRecipy(new ItemInstance(Item.map, 1), "###", "#X#", "###", '#', Item.paper, 'X', Item.compass);
        this.addShapedRecipy(new ItemInstance(Tile.button, 1), "#", "#", '#', Tile.rock);
        this.addShapedRecipy(new ItemInstance(Tile.pressurePlate_stone, 1), "##", '#', Tile.rock);
        this.addShapedRecipy(new ItemInstance(Tile.pressurePlate_wood, 1), "##", '#', Tile.wood);
        this.addShapedRecipy(new ItemInstance(Tile.dispenser, 1), "###", "#X#", "#R#", '#', Tile.stoneBrick, 'X', Item.bow, 'R', Item.redStone);
        this.addShapedRecipy(
            new ItemInstance(Tile.pistonBase, 1), "TTT", "#X#", "#R#", '#', Tile.stoneBrick, 'X', Item.ironIngot, 'R', Item.redStone, 'T', Tile.wood
        );
        this.addShapedRecipy(new ItemInstance(Tile.pistonStickyBase, 1), "S", "P", 'S', Item.slimeBall, 'P', Tile.pistonBase);
        this.addShapedRecipy(new ItemInstance(Item.bed, 1), "###", "XXX", '#', Tile.cloth, 'X', Tile.wood);
        Collections.sort(this.recipies, new Comparator<Recipy>() {
            public int compare(Recipy r0, Recipy r1) {
                if (r0 instanceof ShapelessRecipy && r1 instanceof ShapedRecipy) {
                    return 1;
                } else if (r1 instanceof ShapelessRecipy && r0 instanceof ShapedRecipy) {
                    return -1;
                } else if (r1.size() < r0.size()) {
                    return -1;
                } else {
                    return r1.size() > r0.size() ? 1 : 0;
                }
            }
        });
        System.out.println(this.recipies.size() + " recipes");
    }

    void addShapedRecipy(ItemInstance item, Object... args) {
        String pattern = "";
        int p = 0;
        int width = 0;
        int height = 0;
        if (args[p] instanceof String[]) {
            String[] rows = (String[])args[p++];

            for (int i = 0; i < rows.length; i++) {
                String line = rows[i];
                height++;
                width = line.length();
                pattern = pattern + line;
            }
        } else {
            while (args[p] instanceof String) {
                String line = (String)args[p++];
                height++;
                width = line.length();
                pattern = pattern + line;
            }
        }

        HashMap map = new HashMap();

        while (p < args.length) {
            Character character = (Character)args[p];
            ItemInstance ingredient = null;
            if (args[p + 1] instanceof Item) {
                ingredient = new ItemInstance((Item)args[p + 1]);
            } else if (args[p + 1] instanceof Tile) {
                ingredient = new ItemInstance((Tile)args[p + 1], 1, -1);
            } else if (args[p + 1] instanceof ItemInstance) {
                ingredient = (ItemInstance)args[p + 1];
            }

            map.put(character, ingredient);
            p += 2;
        }

        ItemInstance[] ingredients = new ItemInstance[width * height];

        for (int i = 0; i < width * height; i++) {
            char ch = pattern.charAt(i);
            if (map.containsKey(ch)) {
                ingredients[i] = ((ItemInstance)map.get(ch)).copy();
            } else {
                ingredients[i] = null;
            }
        }

        this.recipies.add(new ShapedRecipy(width, height, ingredients, item));
    }

    void addShapelessRecipy(ItemInstance item, Object... args) {
        ArrayList nearChunks = new ArrayList();

        for (Object arg : args) {
            if (arg instanceof ItemInstance) {
                nearChunks.add(((ItemInstance)arg).copy());
            } else if (arg instanceof Item) {
                nearChunks.add(new ItemInstance((Item)arg));
            } else {
                if (!(arg instanceof Tile)) {
                    throw new RuntimeException("Invalid shapeless recipy!");
                }

                nearChunks.add(new ItemInstance((Tile)arg));
            }
        }

        this.recipies.add(new ShapelessRecipy(item, nearChunks));
    }

    public ItemInstance getItemFor(CraftingContainer craftSlots) {
        for (int i = 0; i < this.recipies.size(); i++) {
            Recipy recipy = this.recipies.get(i);
            if (recipy.matches(craftSlots)) {
                return recipy.assemble(craftSlots);
            }
        }

        return null;
    }

    public List<Recipy> getRecipes() {
        return this.recipies;
    }
}
