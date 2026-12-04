package net.minecraft.world.item;

import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.client.renderer.texture.Icon;
import java.util.Random;
import net.minecraft.locale.I18n;
import net.minecraft.stats.Stats;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.Tile;

public class Item {
    protected static Random random = new Random();
    public static Item[] items = new Item[32000];
    public static Item shovel_iron = new ShovelItem(0, Item.Tier.IRON).setTextureName("iron_shovel").setDescriptionId("shovelIron");
    public static Item pickAxe_iron = new PickaxeItem(1, Item.Tier.IRON).setTextureName("iron_pickaxe").setDescriptionId("pickaxeIron");
    public static Item hatchet_iron = new HatchetItem(2, Item.Tier.IRON).setTextureName("iron_axe").setDescriptionId("hatchetIron");
    public static Item flintAndSteel = new FlintAndSteelItem(3).setTextureName("flint_and_steel").setDescriptionId("flintAndSteel");
    public static Item apple = new FoodItem(4, 4, false).setTextureName("apple").setDescriptionId("apple");
    public static Item bow = new BowItem(5).setTextureName("bow").setDescriptionId("bow");
    public static Item arrow = new Item(6).setTextureName("arrow").setDescriptionId("arrow");
    public static Item coal = new CoalItem(7).setTextureName("coal").setDescriptionId("coal");
    public static Item emerald = new Item(8).setTextureName("diamond").setDescriptionId("emerald");
    public static Item ironIngot = new Item(9).setTextureName("iron_ingot").setDescriptionId("ingotIron");
    public static Item goldIngot = new Item(10).setTextureName("gold_ingot").setDescriptionId("ingotGold");
    public static Item sword_iron = new WeaponItem(11, Item.Tier.IRON).setTextureName("iron_sword").setDescriptionId("swordIron");
    public static Item sword_wood = new WeaponItem(12, Item.Tier.WOOD).setTextureName("wood_sword").setDescriptionId("swordWood");
    public static Item shovel_wood = new ShovelItem(13, Item.Tier.WOOD).setTextureName("wood_shovel").setDescriptionId("shovelWood");
    public static Item pickAxe_wood = new PickaxeItem(14, Item.Tier.WOOD).setTextureName("wood_pickaxe").setDescriptionId("pickaxeWood");
    public static Item hatchet_wood = new HatchetItem(15, Item.Tier.WOOD).setTextureName("wood_axe").setDescriptionId("hatchetWood");
    public static Item sword_stone = new WeaponItem(16, Item.Tier.STONE).setTextureName("stone_sword").setDescriptionId("swordStone");
    public static Item shovel_stone = new ShovelItem(17, Item.Tier.STONE).setTextureName("stone_shovel").setDescriptionId("shovelStone");
    public static Item pickAxe_stone = new PickaxeItem(18, Item.Tier.STONE).setTextureName("stone_pickaxe").setDescriptionId("pickaxeStone");
    public static Item hatchet_stone = new HatchetItem(19, Item.Tier.STONE).setTextureName("stone_axe").setDescriptionId("hatchetStone");
    public static Item sword_emerald = new WeaponItem(20, Item.Tier.EMERALD).setTextureName("diamond_sword").setDescriptionId("swordDiamond");
    public static Item shovel_emerald = new ShovelItem(21, Item.Tier.EMERALD).setTextureName("diamond_shovel").setDescriptionId("shovelDiamond");
    public static Item pickAxe_emerald = new PickaxeItem(22, Item.Tier.EMERALD).setTextureName("diamond_pickaxe").setDescriptionId("pickaxeDiamond");
    public static Item hatchet_emerald = new HatchetItem(23, Item.Tier.EMERALD).setTextureName("diamond_axe").setDescriptionId("hatchetDiamond");
    public static Item stick = new Item(24).setTextureName("stick").handEquipped().setDescriptionId("stick");
    public static Item bowl = new Item(25).setTextureName("bowl").setDescriptionId("bowl");
    public static Item mushroomStew = new BowlFoodItem(26, 10).setTextureName("mushroom_stew").setDescriptionId("mushroomStew");
    public static Item sword_gold = new WeaponItem(27, Item.Tier.GOLD).setTextureName("gold_sword").setDescriptionId("swordGold");
    public static Item shovel_gold = new ShovelItem(28, Item.Tier.GOLD).setTextureName("gold_shovel").setDescriptionId("shovelGold");
    public static Item pickAxe_gold = new PickaxeItem(29, Item.Tier.GOLD).setTextureName("gold_pickaxe").setDescriptionId("pickaxeGold");
    public static Item hatchet_gold = new HatchetItem(30, Item.Tier.GOLD).setTextureName("gold_axe").setDescriptionId("hatchetGold");
    public static Item string = new Item(31).setTextureName("string").setDescriptionId("string");
    public static Item feather = new Item(32).setTextureName("feather").setDescriptionId("feather");
    public static Item sulphur = new Item(33).setTextureName("gunpowder").setDescriptionId("sulphur");
    public static Item hoe_wood = new HoeItem(34, Item.Tier.WOOD).setTextureName("wood_hoe").setDescriptionId("hoeWood");
    public static Item hoe_stone = new HoeItem(35, Item.Tier.STONE).setTextureName("stone_hoe").setDescriptionId("hoeStone");
    public static Item hoe_iron = new HoeItem(36, Item.Tier.IRON).setTextureName("iron_hoe").setDescriptionId("hoeIron");
    public static Item hoe_emerald = new HoeItem(37, Item.Tier.EMERALD).setTextureName("diamond_hoe").setDescriptionId("hoeDiamond");
    public static Item hoe_gold = new HoeItem(38, Item.Tier.GOLD).setTextureName("gold_hoe").setDescriptionId("hoeGold");
    public static Item seeds;
    public static Item wheat = new Item(40).setTextureName("wheat").setDescriptionId("wheat");
    public static Item bread = new FoodItem(41, 5, false).setTextureName("bread").setDescriptionId("bread");
    public static Item helmet_cloth = new ArmorItem(42, 0, 0, 0).setTextureName("leather_helmet").setDescriptionId("helmetCloth");
    public static Item chestplate_cloth = new ArmorItem(43, 0, 0, 1).setTextureName("leather_chestplate").setDescriptionId("chestplateCloth");
    public static Item leggings_cloth = new ArmorItem(44, 0, 0, 2).setTextureName("leather_leggings").setDescriptionId("leggingsCloth");
    public static Item boots_cloth = new ArmorItem(45, 0, 0, 3).setTextureName("leather_boots").setDescriptionId("bootsCloth");
    public static Item helmet_chain = new ArmorItem(46, 1, 1, 0).setTextureName("chainmail_helmet").setDescriptionId("helmetChain");
    public static Item chestplate_chain = new ArmorItem(47, 1, 1, 1).setTextureName("chainmail_chestplate").setDescriptionId("chestplateChain");
    public static Item leggings_chain = new ArmorItem(48, 1, 1, 2).setTextureName("chainmail_leggings").setDescriptionId("leggingsChain");
    public static Item boots_chain = new ArmorItem(49, 1, 1, 3).setTextureName("chainmail_boots").setDescriptionId("bootsChain");
    public static Item helmet_iron = new ArmorItem(50, 2, 2, 0).setTextureName("iron_helmet").setDescriptionId("helmetIron");
    public static Item chestplate_iron = new ArmorItem(51, 2, 2, 1).setTextureName("iron_chestplate").setDescriptionId("chestplateIron");
    public static Item leggings_iron = new ArmorItem(52, 2, 2, 2).setTextureName("iron_leggings").setDescriptionId("leggingsIron");
    public static Item boots_iron = new ArmorItem(53, 2, 2, 3).setTextureName("iron_boots").setDescriptionId("bootsIron");
    public static Item helmet_diamond = new ArmorItem(54, 3, 3, 0).setTextureName("diamond_helmet").setDescriptionId("helmetDiamond");
    public static Item chestplate_diamond = new ArmorItem(55, 3, 3, 1).setTextureName("diamond_chestplate").setDescriptionId("chestplateDiamond");
    public static Item leggings_diamond = new ArmorItem(56, 3, 3, 2).setTextureName("diamond_leggings").setDescriptionId("leggingsDiamond");
    public static Item boots_diamond = new ArmorItem(57, 3, 3, 3).setTextureName("diamond_boots").setDescriptionId("bootsDiamond");
    public static Item helmet_gold = new ArmorItem(58, 1, 4, 0).setTextureName("gold_helmet").setDescriptionId("helmetGold");
    public static Item chestplate_gold = new ArmorItem(59, 1, 4, 1).setTextureName("gold_chestplate").setDescriptionId("chestplateGold");
    public static Item leggings_gold = new ArmorItem(60, 1, 4, 2).setTextureName("gold_leggings").setDescriptionId("leggingsGold");
    public static Item boots_gold = new ArmorItem(61, 1, 4, 3).setTextureName("gold_boots").setDescriptionId("bootsGold");
    public static Item flint = new Item(62).setTextureName("flint").setDescriptionId("flint");
    public static Item porkChop_raw = new FoodItem(63, 3, true).setTextureName("porkchop_raw").setDescriptionId("porkchopRaw");
    public static Item porkChop_cooked = new FoodItem(64, 8, true).setTextureName("porkchop_cooked").setDescriptionId("porkchopCooked");
    public static Item painting = new PaintingItem(65).setTextureName("painting").setDescriptionId("painting");
    public static Item apple_gold = new FoodItem(66, 42, false).setTextureName("apple_golden").setDescriptionId("appleGold");
    public static Item sign = new SignItem(67).setTextureName("sign").setDescriptionId("sign");
    public static Item door_wood = new DoorItem(68, Material.wood).setTextureName("door_wood").setDescriptionId("doorWood");
    public static Item bucket_empty = new BucketItem(69, 0).setTextureName("bucket_empty").setDescriptionId("bucket");
    public static Item bucket_water;
    public static Item bucket_lava;
    public static Item minecart = new MinecartItem(72, 0).setTextureName("minecart_normal").setDescriptionId("minecart");
    public static Item saddle = new SaddleItem(73).setTextureName("saddle").setDescriptionId("saddle");
    public static Item door_iron = new DoorItem(74, Material.metal).setTextureName("door_iron").setDescriptionId("doorIron");
    public static Item redStone = new RedStoneItem(75).setTextureName("redstone_dust").setDescriptionId("redstone");
    public static Item snowBall = new SnowballItem(76).setTextureName("snowball").setDescriptionId("snowball");
    public static Item boat = new BoatItem(77).setTextureName("boat").setDescriptionId("boat");
    public static Item leather = new Item(78).setTextureName("leather").setDescriptionId("leather");
    public static Item milk = new BucketItem(79, -1).setTextureName("bucket_milk").setDescriptionId("milk").setCraftingRemainingItem(bucket_empty);
    public static Item brick = new Item(80).setTextureName("brick").setDescriptionId("brick");
    public static Item clay = new Item(81).setTextureName("clay_ball").setDescriptionId("clay");
    public static Item reeds = new TilePlanterItem(82, Tile.reeds).setTextureName("reeds").setDescriptionId("reeds");
    public static Item paper = new Item(83).setTextureName("paper").setDescriptionId("paper");
    public static Item book = new Item(84).setTextureName("book_normal").setDescriptionId("book");
    public static Item slimeBall = new Item(85).setTextureName("slimeball").setDescriptionId("slimeball");
    public static Item minecart_chest = new MinecartItem(86, 1).setTextureName("minecart_chest").setDescriptionId("minecartChest");
    public static Item minecart_furnace = new MinecartItem(87, 2).setTextureName("minecart_furnace").setDescriptionId("minecartFurnace");
    public static Item egg = new EggItem(88).setTextureName("egg").setDescriptionId("egg");
    public static Item compass = new Item(89).setTextureName("compass").setDescriptionId("compass");
    public static Item fishingRod = new FishingRodItem(90).setTextureName("fishing_rod").setDescriptionId("fishingRod");
    public static Item clock = new Item(91).setTextureName("clock").setDescriptionId("clock");
    public static Item yellowDust = new Item(92).setTextureName("glowstone_dust").setDescriptionId("yellowDust");
    public static Item fish_raw = new FoodItem(93, 2, false).setTextureName("fish_raw").setDescriptionId("fishRaw");
    public static Item fish_cooked = new FoodItem(94, 5, false).setTextureName("fish_cooked").setDescriptionId("fishCooked");
    public static Item dye_powder = new DyePowderItem(95).setTextureName("dye_powder").setDescriptionId("dyePowder");
    public static Item bone = new Item(96).setTextureName("bone").setDescriptionId("bone").handEquipped();
    public static Item sugar = new Item(97).setTextureName("sugar").setDescriptionId("sugar").handEquipped();
    public static Item cake = new TilePlanterItem(98, Tile.cake).setMaxStackSize(1).setTextureName("cake").setDescriptionId("cake");
    public static Item bed = new BedItem(99).setMaxStackSize(1).setTextureName("bed").setDescriptionId("bed");
    public static Item diode = new TilePlanterItem(100, Tile.diode_off).setTextureName("repeater").setDescriptionId("diode");
    public static Item cookie = new StackableFoodItem(101, 1, false, 8).setTextureName("cookie").setDescriptionId("cookie");
    public static MapItem map = (MapItem)new MapItem(102).setTextureName("map_filled").setDescriptionId("map");
    public static ShearsItem shears = (ShearsItem)new ShearsItem(103).setTextureName("shears").setDescriptionId("shears");
    public static Item record_01 = new RecordingItem(2000, "13").setTextureName("record_13").setDescriptionId("record");
    public static Item record_02 = new RecordingItem(2001, "cat").setTextureName("record_cat").setDescriptionId("record");
    public final int id;
    protected int maxStackSize = 64;
    private int maxDamage = 0;
    protected Icon icon;
    private String textureName;
    protected boolean handEquipped = false;
    protected boolean isStackedByData = false;
    private Item craftingRemainingItem = null;
    private String descriptionId;

    protected Item(int id) {
        this.id = 256 + id;
        if (items[256 + id] != null) {
            System.out.println("CONFLICT @ " + id);
        }

        items[256 + id] = this;
    }

    public Item setMaxStackSize(int max) {
        this.maxStackSize = max;
        return this;
    }

    /** Names this item's texture: {@code /textures/items/<name>.png}. */
    public Item setTextureName(String name) {
        this.textureName = name;
        return this;
    }

    public String getTextureName() {
        return this.textureName;
    }

    /** Asks the item atlas for this item's icons. Called every time the atlas is rebuilt. */
    public void registerIcons(IconRegister register) {
        this.icon = this.textureName != null ? register.registerIcon(this.textureName) : register.getMissingIcon();
    }

    /** Registers the icons of every item; block items keep using block textures and register nothing. */
    public static void registerAllIcons(IconRegister register) {
        for (Item item : items) {
            if (item != null) {
                item.registerIcons(register);
            }
        }
    }

    /** The icon this item is drawn with; it lives in the item atlas unless {@link #hasBlockIcon()}. */
    public Icon getIcon(int auxValue) {
        return this.icon;
    }

    public final Icon getIcon(ItemInstance item) {
        return this.getIcon(item.getAuxValue());
    }

    /** Whether {@link #getIcon(int)} returns a block texture (from the block atlas) instead of an item texture. */
    public boolean hasBlockIcon() {
        return false;
    }

    public boolean useOn(ItemInstance itemInstance, Player player, Level level, int x, int y, int z, int face) {
        return false;
    }

    public float getDestroySpeed(ItemInstance itemInstance, Tile tile) {
        return 1.0F;
    }

    public ItemInstance use(ItemInstance itemInstance, Level level, Player player) {
        return itemInstance;
    }

    public int getMaxStackSize() {
        return this.maxStackSize;
    }

    public int getLevelDataForAuxValue(int auxValue) {
        return 0;
    }

    public boolean isStackedByData() {
        return this.isStackedByData;
    }

    protected Item setStackedByData(boolean isStackedByData) {
        this.isStackedByData = isStackedByData;
        return this;
    }

    public int getMaxDamage() {
        return this.maxDamage;
    }

    protected Item setMaxDamage(int maxDamage) {
        this.maxDamage = maxDamage;
        return this;
    }

    public boolean canBeDepleted() {
        return this.maxDamage > 0 && !this.isStackedByData;
    }

    public boolean hurtEnemy(ItemInstance itemInstance, Mob mob, Mob attacker) {
        return false;
    }

    public boolean mineBlock(ItemInstance itemInstance, int tile, int x, int y, int z, Mob attacker) {
        return false;
    }

    public int getAttackDamage(Entity entity) {
        return 1;
    }

    public boolean canDestroySpecial(Tile tile) {
        return false;
    }

    public void interactEnemy(ItemInstance itemInstance, Mob mob) {
    }

    public Item handEquipped() {
        this.handEquipped = true;
        return this;
    }

    public boolean isHandEquipped() {
        return this.handEquipped;
    }

    public boolean isMirroredArt() {
        return false;
    }

    public Item setDescriptionId(String id) {
        this.descriptionId = "item." + id;
        return this;
    }

    public String getDescriptionId() {
        return this.descriptionId;
    }

    public String getDescriptionId(ItemInstance instance) {
        return this.descriptionId;
    }

    public Item setCraftingRemainingItem(Item craftingRemainingItem) {
        if (this.maxStackSize > 1) {
            throw new IllegalArgumentException("Max stack size must be 1 for items with crafting results");
        }

        this.craftingRemainingItem = craftingRemainingItem;
        return this;
    }

    public Item getCraftingRemainingItem() {
        return this.craftingRemainingItem;
    }

    public boolean hasCraftingRemainingItem() {
        return this.craftingRemainingItem != null;
    }

    public String getName() {
        return I18n.get(this.getDescriptionId() + ".name");
    }

    public int getColor(int data) {
        return 16777215;
    }

    public void tickInInventory(ItemInstance item, Level level, Entity e, int slot, boolean selected) {
    }

    public void crafted(ItemInstance item, Level level, Player player) {
    }

    static {
        seeds = new SeedItem(39, Tile.crops.id).setTextureName("seeds_wheat").setDescriptionId("seeds");
        bucket_water = new BucketItem(70, Tile.water.id).setTextureName("bucket_water").setDescriptionId("bucketWater").setCraftingRemainingItem(bucket_empty);
        bucket_lava = new BucketItem(71, Tile.lava.id).setTextureName("bucket_lava").setDescriptionId("bucketLava").setCraftingRemainingItem(bucket_empty);
        Stats.initItemStats();
    }

    protected enum Tier {
        WOOD(0, 59, 2.0F, 0),
        STONE(1, 131, 4.0F, 1),
        IRON(2, 250, 6.0F, 2),
        EMERALD(3, 1561, 8.0F, 3),
        GOLD(0, 32, 12.0F, 0);

        private final int level;
        private final int uses;
        private final float speed;
        private final int damage;

        Tier(int level, int uses, float speed, int damage) {
            this.level = level;
            this.uses = uses;
            this.speed = speed;
            this.damage = damage;
        }

        public int getUses() {
            return this.uses;
        }

        public float getSpeed() {
            return this.speed;
        }

        public int getAttackDamageBonus() {
            return this.damage;
        }

        public int getLevel() {
            return this.level;
        }
    }
}
