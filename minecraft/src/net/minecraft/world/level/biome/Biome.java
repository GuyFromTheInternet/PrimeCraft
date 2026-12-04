package net.minecraft.world.level.biome;

import java.awt.Color;
import java.util.ArrayList;
import java.util.List;
import java.util.Random;
import net.minecraft.world.entity.MobCategory;
import net.minecraft.world.entity.animal.Chicken;
import net.minecraft.world.entity.animal.Cow;
import net.minecraft.world.entity.animal.Pig;
import net.minecraft.world.entity.animal.Sheep;
import net.minecraft.world.entity.animal.Squid;
import net.minecraft.world.entity.monster.Creeper;
import net.minecraft.world.entity.monster.Skeleton;
import net.minecraft.world.entity.monster.Slime;
import net.minecraft.world.entity.monster.Spider;
import net.minecraft.world.entity.monster.Zombie;
import net.minecraft.world.level.levelgen.feature.BasicTree;
import net.minecraft.world.level.levelgen.feature.Feature;
import net.minecraft.world.level.levelgen.feature.TreeFeature;
import net.minecraft.world.level.tile.Tile;

public class Biome {
    public static final Biome rainForest = new RainforestBiome().setColor(588342).setName("Rainforest").setLeafColor(2094168);
    public static final Biome swampland = new SwampBiome().setColor(522674).setName("Swampland").setLeafColor(9154376);
    public static final Biome seasonalForest = new Biome().setColor(10215459).setName("Seasonal Forest");
    public static final Biome forest = new ForestBiome().setColor(353825).setName("Forest").setLeafColor(5159473);
    public static final Biome savanna = new FlatBiome().setColor(14278691).setName("Savanna");
    public static final Biome shrubland = new Biome().setColor(10595616).setName("Shrubland");
    public static final Biome taiga = new TaigaBiome().setColor(3060051).setName("Taiga").setSnowCovered().setLeafColor(8107825);
    public static final Biome desert = new FlatBiome().setColor(16421912).setName("Desert").setRainless();
    public static final Biome plains = new FlatBiome().setColor(16767248).setName("Plains");
    public static final Biome iceDesert = new FlatBiome().setColor(16772499).setName("Ice Desert").setSnowCovered().setRainless().setLeafColor(12899129);
    public static final Biome tundra = new Biome().setColor(5762041).setName("Tundra").setSnowCovered().setLeafColor(12899129);
    public static final Biome hell = new HellBiome().setColor(16711680).setName("Hell").setRainless();
    public static final Biome sky = new SkyBiome().setColor(8421631).setName("Sky").setRainless();
    public String name;
    public int color;
    public byte topMaterial = (byte)Tile.grass.id;
    public byte material = (byte)Tile.dirt.id;
    public int leafColor = 5169201;
    protected List<Biome.MobSpawnerData> enemies = new ArrayList<>();
    protected List<Biome.MobSpawnerData> friendlies = new ArrayList<>();
    protected List<Biome.MobSpawnerData> waterFriendlies = new ArrayList<>();
    private boolean snowCovered;
    private boolean rainAllowed = true;
    private static Biome[] map = new Biome[4096];

    protected Biome() {
        this.enemies.add(new Biome.MobSpawnerData(Spider.class, 10));
        this.enemies.add(new Biome.MobSpawnerData(Zombie.class, 10));
        this.enemies.add(new Biome.MobSpawnerData(Skeleton.class, 10));
        this.enemies.add(new Biome.MobSpawnerData(Creeper.class, 10));
        this.enemies.add(new Biome.MobSpawnerData(Slime.class, 10));
        this.friendlies.add(new Biome.MobSpawnerData(Sheep.class, 12));
        this.friendlies.add(new Biome.MobSpawnerData(Pig.class, 10));
        this.friendlies.add(new Biome.MobSpawnerData(Chicken.class, 10));
        this.friendlies.add(new Biome.MobSpawnerData(Cow.class, 8));
        this.waterFriendlies.add(new Biome.MobSpawnerData(Squid.class, 10));
    }

    private Biome setRainless() {
        this.rainAllowed = false;
        return this;
    }

    public static void recalc() {
        for (int a = 0; a < 64; a++) {
            for (int b = 0; b < 64; b++) {
                map[a + b * 64] = _getBiome(a / 63.0F, b / 63.0F);
            }
        }

        desert.topMaterial = desert.material = (byte)Tile.sand.id;
        iceDesert.topMaterial = iceDesert.material = (byte)Tile.sand.id;
    }

    public Feature getTreeFeature(Random random) {
        return random.nextInt(10) == 0 ? new BasicTree() : new TreeFeature();
    }

    protected Biome setSnowCovered() {
        this.snowCovered = true;
        return this;
    }

    protected Biome setName(String name) {
        this.name = name;
        return this;
    }

    protected Biome setLeafColor(int leafColor) {
        this.leafColor = leafColor;
        return this;
    }

    protected Biome setColor(int color) {
        this.color = color;
        return this;
    }

    public static Biome getBiome(double temperature, double downfall) {
        int a = (int)(temperature * 63.0);
        int b = (int)(downfall * 63.0);
        return map[a + b * 64];
    }

    public static Biome _getBiome(float temperature, float downfall) {
        downfall *= temperature;
        if (temperature < 0.1F) {
            return tundra;
        }

        if (downfall < 0.2F) {
            if (temperature < 0.5F) {
                return tundra;
            } else {
                return temperature < 0.95F ? savanna : desert;
            }
        } else if (downfall > 0.5F && temperature < 0.7F) {
            return swampland;
        } else if (temperature < 0.5F) {
            return taiga;
        } else if (temperature < 0.97F) {
            return downfall < 0.35F ? shrubland : forest;
        } else if (downfall < 0.45F) {
            return plains;
        } else {
            return downfall < 0.9F ? seasonalForest : rainForest;
        }
    }

    public int getSkyColor(float temp) {
        temp /= 3.0F;
        if (temp < -1.0F) {
            temp = -1.0F;
        }

        if (temp > 1.0F) {
            temp = 1.0F;
        }

        return Color.getHSBColor(0.62222224F - temp * 0.05F, 0.5F + temp * 0.1F, 1.0F).getRGB();
    }

    public List<Biome.MobSpawnerData> getMobs(MobCategory category) {
        if (category == MobCategory.monster) {
            return this.enemies;
        } else if (category == MobCategory.creature) {
            return this.friendlies;
        } else {
            return category == MobCategory.waterCreature ? this.waterFriendlies : null;
        }
    }

    public boolean isSnowCovered() {
        return this.snowCovered;
    }

    public boolean canRain() {
        return this.snowCovered ? false : this.rainAllowed;
    }

    static {
        recalc();
    }

    public static class MobSpawnerData {
        public Class mobClass;
        public int randomWeight;

        public MobSpawnerData(Class mobClass, int randomWeight) {
            this.mobClass = mobClass;
            this.randomWeight = randomWeight;
        }
    }
}
