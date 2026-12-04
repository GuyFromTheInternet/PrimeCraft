package net.minecraft.stats;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import net.minecraft.locale.I18n;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.item.crafting.FurnaceRecipes;
import net.minecraft.world.item.crafting.Recipes;
import net.minecraft.world.item.crafting.Recipy;
import net.minecraft.world.level.tile.Tile;

public class Stats {
    protected static Map<Integer, Stat> idToStatMap = new HashMap<>();
    public static List<Stat> allStats = new ArrayList<>();
    public static List<Stat> general = new ArrayList<>();
    public static List<ItemStat> itemStats = new ArrayList<>();
    public static List<ItemStat> blockStats = new ArrayList<>();
    public static Stat startGame = new GeneralStat(1000, I18n.get("stat.startGame")).setLocalOnly().register();
    public static Stat createWorld = new GeneralStat(1001, I18n.get("stat.createWorld")).setLocalOnly().register();
    public static Stat loadWorld = new GeneralStat(1002, I18n.get("stat.loadWorld")).setLocalOnly().register();
    public static Stat joinMultiplayer = new GeneralStat(1003, I18n.get("stat.joinMultiplayer")).setLocalOnly().register();
    public static Stat leaveGame = new GeneralStat(1004, I18n.get("stat.leaveGame")).setLocalOnly().register();
    public static Stat playOneMinute = new GeneralStat(1100, I18n.get("stat.playOneMinute"), Stat.timeFormat).setLocalOnly().register();
    public static Stat walkOneCm = new GeneralStat(2000, I18n.get("stat.walkOneCm"), Stat.distanceFormat).setLocalOnly().register();
    public static Stat swimOneCm = new GeneralStat(2001, I18n.get("stat.swimOneCm"), Stat.distanceFormat).setLocalOnly().register();
    public static Stat fallOneCm = new GeneralStat(2002, I18n.get("stat.fallOneCm"), Stat.distanceFormat).setLocalOnly().register();
    public static Stat climbOneCm = new GeneralStat(2003, I18n.get("stat.climbOneCm"), Stat.distanceFormat).setLocalOnly().register();
    public static Stat flyOneCm = new GeneralStat(2004, I18n.get("stat.flyOneCm"), Stat.distanceFormat).setLocalOnly().register();
    public static Stat diveOneCm = new GeneralStat(2005, I18n.get("stat.diveOneCm"), Stat.distanceFormat).setLocalOnly().register();
    public static Stat minecartOneCm = new GeneralStat(2006, I18n.get("stat.minecartOneCm"), Stat.distanceFormat).setLocalOnly().register();
    public static Stat boatOneCm = new GeneralStat(2007, I18n.get("stat.boatOneCm"), Stat.distanceFormat).setLocalOnly().register();
    public static Stat pigOneCm = new GeneralStat(2008, I18n.get("stat.pigOneCm"), Stat.distanceFormat).setLocalOnly().register();
    public static Stat jump = new GeneralStat(2010, I18n.get("stat.jump")).setLocalOnly().register();
    public static Stat drop = new GeneralStat(2011, I18n.get("stat.drop")).setLocalOnly().register();
    public static Stat damageDealt = new GeneralStat(2020, I18n.get("stat.damageDealt")).register();
    public static Stat damageTaken = new GeneralStat(2021, I18n.get("stat.damageTaken")).register();
    public static Stat deaths = new GeneralStat(2022, I18n.get("stat.deaths")).register();
    public static Stat mobKills = new GeneralStat(2023, I18n.get("stat.mobKills")).register();
    public static Stat playerKills = new GeneralStat(2024, I18n.get("stat.playerKills")).register();
    public static Stat fishCaught = new GeneralStat(2025, I18n.get("stat.fishCaught")).register();
    public static Stat[] blockMined = createMinedStats("stat.mineBlock", 16777216);
    public static Stat[] itemCrafted;
    public static Stat[] itemUsed;
    public static Stat[] itemBroken;
    private static boolean tileStatsDone = false;
    private static boolean itemStatsDone = false;

    public static void init() {
    }

    public static void initTileStats() {
        itemUsed = createUsedStats(itemUsed, "stat.useItem", 16908288, 0, Tile.tiles.length);
        itemBroken = createBrokenStats(itemBroken, "stat.breakItem", 16973824, 0, Tile.tiles.length);
        tileStatsDone = true;
        initCraftedStats();
    }

    public static void initItemStats() {
        itemUsed = createUsedStats(itemUsed, "stat.useItem", 16908288, Tile.tiles.length, 32000);
        itemBroken = createBrokenStats(itemBroken, "stat.breakItem", 16973824, Tile.tiles.length, 32000);
        itemStatsDone = true;
        initCraftedStats();
    }

    public static void initCraftedStats() {
        if (tileStatsDone && itemStatsDone) {
            HashSet<Integer> integers = new HashSet<>();

            for (Recipy recipe : Recipes.getInstance().getRecipes()) {
                integers.add(recipe.getResult().id);
            }

            for (ItemInstance item : FurnaceRecipes.getInstance().getRecipes().values()) {
                integers.add(item.id);
            }

            itemCrafted = new Stat[32000];

            for (Integer id : integers) {
                if (Item.items[id] != null) {
                    String name = I18n.get("stat.craftItem", Item.items[id].getName());
                    itemCrafted[id] = new ItemStat(16842752 + id, name, id).register();
                }
            }

            mergeVariants(itemCrafted);
        }
    }

    private static Stat[] createMinedStats(String id, int baseId) {
        Stat[] stats = new Stat[256];

        for (int i = 0; i < 256; i++) {
            if (Tile.tiles[i] != null && Tile.tiles[i].hasMinedStat()) {
                String name = I18n.get(id, Tile.tiles[i].getName());
                stats[i] = new ItemStat(baseId + i, name, i).register();
                blockStats.add((ItemStat)stats[i]);
            }
        }

        mergeVariants(stats);
        return stats;
    }

    private static Stat[] createUsedStats(Stat[] stats, String id, int baseId, int from, int to) {
        if (stats == null) {
            stats = new Stat[32000];
        }

        for (int i = from; i < to; i++) {
            if (Item.items[i] != null) {
                String name = I18n.get(id, Item.items[i].getName());
                stats[i] = new ItemStat(baseId + i, name, i).register();
                if (i >= Tile.tiles.length) {
                    itemStats.add((ItemStat)stats[i]);
                }
            }
        }

        mergeVariants(stats);
        return stats;
    }

    private static Stat[] createBrokenStats(Stat[] stats, String id, int baseId, int from, int to) {
        if (stats == null) {
            stats = new Stat[32000];
        }

        for (int i = from; i < to; i++) {
            if (Item.items[i] != null && Item.items[i].canBeDepleted()) {
                String name = I18n.get(id, Item.items[i].getName());
                stats[i] = new ItemStat(baseId + i, name, i).register();
            }
        }

        mergeVariants(stats);
        return stats;
    }

    private static void mergeVariants(Stat[] stats) {
        mergeStat(stats, Tile.calmWater.id, Tile.water.id);
        mergeStat(stats, Tile.calmLava.id, Tile.calmLava.id);
        mergeStat(stats, Tile.litPumpkin.id, Tile.pumpkin.id);
        mergeStat(stats, Tile.furnace_lit.id, Tile.furnace.id);
        mergeStat(stats, Tile.redStoneOre_lit.id, Tile.redStoneOre.id);
        mergeStat(stats, Tile.diode_on.id, Tile.diode_off.id);
        mergeStat(stats, Tile.notGate_on.id, Tile.notGate_off.id);
        mergeStat(stats, Tile.mushroom2.id, Tile.mushroom1.id);
        mergeStat(stats, Tile.stoneSlab.id, Tile.stoneSlabHalf.id);
        mergeStat(stats, Tile.grass.id, Tile.dirt.id);
        mergeStat(stats, Tile.farmland.id, Tile.dirt.id);
    }

    private static void mergeStat(Stat[] stats, int from, int to) {
        if (stats[from] != null && stats[to] == null) {
            stats[to] = stats[from];
        } else {
            allStats.remove(stats[from]);
            blockStats.remove(stats[from]);
            general.remove(stats[from]);
            stats[from] = stats[to];
        }
    }

    public static Stat getStat(int id) {
        return idToStatMap.get(id);
    }

    static {
        Achievements.init();
    }
}
