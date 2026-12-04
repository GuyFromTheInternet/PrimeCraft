package net.minecraft.stats;

import java.util.ArrayList;
import java.util.List;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.tile.Tile;

public class Achievements {
    public static int minX;
    public static int minY;
    public static int maxX;
    public static int maxY;
    public static List<Achievement> achievements = new ArrayList<>();
    public static Achievement openInventory = new Achievement(0, "openInventory", 0, 0, Item.book, null).setLocalOnly().register();
    public static Achievement mineWood = new Achievement(1, "mineWood", 2, 1, Tile.treeTrunk, openInventory).register();
    public static Achievement buildWorkBench = new Achievement(2, "buildWorkBench", 4, -1, Tile.workBench, mineWood).register();
    public static Achievement buildPickaxe = new Achievement(3, "buildPickaxe", 4, 2, Item.pickAxe_wood, buildWorkBench).register();
    public static Achievement buildFurnace = new Achievement(4, "buildFurnace", 3, 4, Tile.furnace_lit, buildPickaxe).register();
    public static Achievement acquireIron = new Achievement(5, "acquireIron", 1, 4, Item.ironIngot, buildFurnace).register();
    public static Achievement buildHoe = new Achievement(6, "buildHoe", 2, -3, Item.hoe_wood, buildWorkBench).register();
    public static Achievement makeBread = new Achievement(7, "makeBread", -1, -3, Item.bread, buildHoe).register();
    public static Achievement bakeCake = new Achievement(8, "bakeCake", 0, -5, Item.cake, buildHoe).register();
    public static Achievement buildBetterPickaxe = new Achievement(9, "buildBetterPickaxe", 6, 2, Item.pickAxe_stone, buildPickaxe).register();
    public static Achievement cookFish = new Achievement(10, "cookFish", 2, 6, Item.fish_cooked, buildFurnace).register();
    public static Achievement onARail = new Achievement(11, "onARail", 2, 3, Tile.rail, acquireIron).setOtherFrame().register();
    public static Achievement buildSword = new Achievement(12, "buildSword", 6, -1, Item.sword_wood, buildWorkBench).register();
    public static Achievement killEnemy = new Achievement(13, "killEnemy", 8, -1, Item.bone, buildSword).register();
    public static Achievement killCow = new Achievement(14, "killCow", 7, -3, Item.leather, buildSword).register();
    public static Achievement flyPig = new Achievement(15, "flyPig", 8, -4, Item.saddle, killCow).setOtherFrame().register();

    public static void init() {
    }

    static {
        System.out.println(achievements.size() + " achievements");
    }
}
