package net.minecraft.world.level.tile;

import java.util.ArrayList;
import java.util.Random;
import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.locale.I18n;
import net.minecraft.stats.Stats;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.ClothTileItem;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.item.LeafTileItem;
import net.minecraft.world.item.PistonItem;
import net.minecraft.world.item.SaplingTileItem;
import net.minecraft.world.item.StoneSlabTileItem;
import net.minecraft.world.item.TileItem;
import net.minecraft.world.item.TreeTileItem;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.entity.SignTileEntity;
import net.minecraft.world.phys.AABB;
import net.minecraft.world.phys.HitResult;
import net.minecraft.world.phys.Vec3;

public class Tile implements Cloneable {
    public static final Tile.SoundType SOUND_NORMAL = new Tile.SoundType("stone", 1.0F, 1.0F);
    public static final Tile.SoundType SOUND_WOOD = new Tile.SoundType("wood", 1.0F, 1.0F);
    public static final Tile.SoundType SOUND_GRAVEL = new Tile.SoundType("gravel", 1.0F, 1.0F);
    public static final Tile.SoundType SOUND_GRASS = new Tile.SoundType("grass", 1.0F, 1.0F);
    public static final Tile.SoundType SOUND_STONE = new Tile.SoundType("stone", 1.0F, 1.0F);
    public static final Tile.SoundType SOUND_METAL = new Tile.SoundType("stone", 1.0F, 1.5F);
    public static final Tile.SoundType SOUND_GLASS = new Tile.SoundType("stone", 1.0F, 1.0F) {
        public String getBreakSound() {
            return "random.glass";
        }
    };
    public static final Tile.SoundType SOUND_CLOTH = new Tile.SoundType("cloth", 1.0F, 1.0F);
    public static final Tile.SoundType SOUND_SAND = new Tile.SoundType("sand", 1.0F, 1.0F) {
        public String getBreakSound() {
            return "step.gravel";
        }
    };
    public static final Tile[] tiles = new Tile[256];
    public static final boolean[] shouldTick = new boolean[256];
    public static final boolean[] solid = new boolean[256];
    public static final boolean[] isEntityTile = new boolean[256];
    public static final int[] lightBlock = new int[256];
    public static final boolean[] transculent = new boolean[256];
    public static final int[] lightEmission = new int[256];
    /**
     * Blocks that give off their light only through the faces that glow ({@link #getGlow}): a jack-o'-lantern through
     * its carved face, a lit furnace through its fire. The light engine starts their light in the place in front of each
     * glowing face rather than in their own (see LightUpdate), so it reaches round their sides and back only as far as
     * it spreads from there, none comes out of a covered face, and their other faces are lit only by the light round
     * them.
     */
    public static final boolean[] facedLight = new boolean[256];
    public static final boolean[] sendTileData = new boolean[256];
    public static final Tile rock = new StoneTile(1).setTextureName("stone").setDestroyTime(1.5F).setExplodeable(10.0F).setSoundType(SOUND_STONE).setDescriptionId("stone");
    public static final GrassTile grass = (GrassTile)new GrassTile(2).setTextureName("grass").setDestroyTime(0.6F).setSoundType(SOUND_GRASS).setDescriptionId("grass");
    public static final Tile dirt = new DirtTile(3).setTextureName("dirt").setDestroyTime(0.5F).setSoundType(SOUND_GRAVEL).setDescriptionId("dirt");
    public static final Tile stoneBrick = new Tile(4, Material.stone)
        .setTextureName("cobblestone")
        .setDestroyTime(2.0F)
        .setExplodeable(10.0F)
        .setSoundType(SOUND_STONE)
        .setDescriptionId("stonebrick");
    public static final Tile wood = new Tile(5, Material.wood)
        .setTextureName("planks_oak")
        .setDestroyTime(2.0F)
        .setExplodeable(5.0F)
        .setSoundType(SOUND_WOOD)
        .setDescriptionId("wood")
        .sendTileData();
    public static final Tile sapling = new Sapling(6).setTextureName("sapling").setDestroyTime(0.0F).setSoundType(SOUND_GRASS).setDescriptionId("sapling").sendTileData();
    public static final Tile unbreakable = new Tile(7, Material.stone)
        .setTextureName("bedrock")
        .setNoDestroyTime()
        .setExplodeable(6000000.0F)
        .setSoundType(SOUND_STONE)
        .setDescriptionId("bedrock")
        .setNoMinedStat();
    public static final Tile water = new LiquidTileDynamic(8, Material.water)
        .setTextureName("water")
        .setDestroyTime(100.0F)
        .setLightBlock(3)
        .setDescriptionId("water")
        .setNoMinedStat()
        .sendTileData();
    public static final Tile calmWater = new LiquidTileStatic(9, Material.water)
        .setTextureName("water")
        .setDestroyTime(100.0F)
        .setLightBlock(3)
        .setDescriptionId("water")
        .setNoMinedStat()
        .sendTileData();
    public static final Tile lava = new LiquidTileDynamic(10, Material.lava)
        .setTextureName("lava")
        .setDestroyTime(0.0F)
        .setLightEmission(1.0F)
        .setLightBlock(255)
        .setDescriptionId("lava")
        .setNoMinedStat()
        .sendTileData();
    public static final Tile calmLava = new LiquidTileStatic(11, Material.lava)
        .setTextureName("lava")
        .setDestroyTime(100.0F)
        .setLightEmission(1.0F)
        .setLightBlock(255)
        .setDescriptionId("lava")
        .setNoMinedStat()
        .sendTileData();
    public static final Tile sand = new SandTile(12).setTextureName("sand").setDestroyTime(0.5F).setSoundType(SOUND_SAND).setDescriptionId("sand");
    public static final Tile gravel = new GravelTile(13).setTextureName("gravel").setDestroyTime(0.6F).setSoundType(SOUND_GRAVEL).setDescriptionId("gravel");
    public static final Tile goldOre = new OreTile(14).setTextureName("gold_ore").setDestroyTime(3.0F).setExplodeable(5.0F).setSoundType(SOUND_STONE).setDescriptionId("oreGold");
    public static final Tile ironOre = new OreTile(15).setTextureName("iron_ore").setDestroyTime(3.0F).setExplodeable(5.0F).setSoundType(SOUND_STONE).setDescriptionId("oreIron");
    public static final Tile coalOre = new OreTile(16).setTextureName("coal_ore").setDestroyTime(3.0F).setExplodeable(5.0F).setSoundType(SOUND_STONE).setDescriptionId("oreCoal");
    public static final Tile treeTrunk = new TreeTile(17).setTextureName("log").setDestroyTime(2.0F).setSoundType(SOUND_WOOD).setDescriptionId("log").sendTileData();
    public static final LeafTile leaves = (LeafTile)new LeafTile(18)
        .setTextureName("leaves")
        .setDestroyTime(0.2F)
        .setLightBlock(1)
        .setSoundType(SOUND_GRASS)
        .setDescriptionId("leaves")
        .setNoMinedStat()
        .sendTileData();
    public static final Tile sponge = new Sponge(19).setTextureName("sponge").setDestroyTime(0.6F).setSoundType(SOUND_GRASS).setDescriptionId("sponge");
    public static final Tile glass = new GlassTile(20, Material.glass, false).setTextureName("glass").setDestroyTime(0.3F).setSoundType(SOUND_GLASS).setDescriptionId("glass");
    public static final Tile lapisOre = new OreTile(21).setTextureName("lapis_ore").setDestroyTime(3.0F).setExplodeable(5.0F).setSoundType(SOUND_STONE).setDescriptionId("oreLapis");
    public static final Tile lapisBlock = new Tile(22, Material.stone)
        .setTextureName("lapis_block")
        .setDestroyTime(3.0F)
        .setExplodeable(5.0F)
        .setSoundType(SOUND_STONE)
        .setDescriptionId("blockLapis");
    public static final Tile dispenser = new DispenserTile(23).setTextureName("dispenser").setDestroyTime(3.5F).setSoundType(SOUND_STONE).setDescriptionId("dispenser").sendTileData();
    public static final Tile sandStone = new SandStoneTile(24).setTextureName("sandstone").setSoundType(SOUND_STONE).setDestroyTime(0.8F).setDescriptionId("sandStone");
    public static final Tile musicBlock = new MusicTile(25).setTextureName("noteblock").setDestroyTime(0.8F).setDescriptionId("musicBlock").sendTileData();
    public static final Tile bed = new BedTile(26).setTextureName("bed").setDestroyTime(0.2F).setDescriptionId("bed").setNoMinedStat().sendTileData();
    public static final Tile goldenRail = new RailTile(27, true)
        .setTextureName("rail_golden")
        .setDestroyTime(0.7F)
        .setSoundType(SOUND_METAL)
        .setDescriptionId("goldenRail")
        .sendTileData();
    public static final Tile detectorRail = new DetectorRailTile(28)
        .setTextureName("rail_detector")
        .setDestroyTime(0.7F)
        .setSoundType(SOUND_METAL)
        .setDescriptionId("detectorRail")
        .sendTileData();
    public static final Tile pistonStickyBase = new PistonBaseTile(29, true).setTextureName("piston").setDescriptionId("pistonStickyBase").sendTileData();
    public static final Tile web = new WebTile(30).setTextureName("web").setLightBlock(1).setDestroyTime(4.0F).setDescriptionId("web");
    public static final TallGrass tallgrass = (TallGrass)new TallGrass(31).setDestroyTime(0.0F).setSoundType(SOUND_GRASS).setDescriptionId("tallgrass");
    public static final DeadBush deadBush = (DeadBush)new DeadBush(32).setTextureName("deadbush").setDestroyTime(0.0F).setSoundType(SOUND_GRASS).setDescriptionId("deadbush");
    public static final Tile pistonBase = new PistonBaseTile(33, false).setTextureName("piston").setDescriptionId("pistonBase").sendTileData();
    public static final PistonArmTile pistonArm = (PistonArmTile)new PistonArmTile(34).setTextureName("piston").sendTileData();
    public static final Tile cloth = new ClothTile().setDestroyTime(0.8F).setSoundType(SOUND_CLOTH).setDescriptionId("cloth").sendTileData();
    public static final PistonPieceTile pistonPiece = (PistonPieceTile)new PistonPieceTile(36).setTextureName("piston_side");
    public static final Bush flower = (Bush)new Bush(37).setTextureName("flower_dandelion").setDestroyTime(0.0F).setSoundType(SOUND_GRASS).setDescriptionId("flower");
    public static final Bush rose = (Bush)new Bush(38).setTextureName("flower_rose").setDestroyTime(0.0F).setSoundType(SOUND_GRASS).setDescriptionId("rose");
    public static final Bush mushroom1 = (Bush)new Mushroom(39)
        .setTextureName("mushroom_brown")
        .setDestroyTime(0.0F)
        .setSoundType(SOUND_GRASS)
        .setLightEmission(0.125F)
        .setDescriptionId("mushroom");
    public static final Bush mushroom2 = (Bush)new Mushroom(40).setTextureName("mushroom_red").setDestroyTime(0.0F).setSoundType(SOUND_GRASS).setDescriptionId("mushroom");
    public static final Tile goldBlock = new MetalTile(41)
        .setTextureName("gold_block")
        .setDestroyTime(3.0F)
        .setExplodeable(10.0F)
        .setSoundType(SOUND_METAL)
        .setDescriptionId("blockGold");
    public static final Tile ironBlock = new MetalTile(42)
        .setTextureName("iron_block")
        .setDestroyTime(5.0F)
        .setExplodeable(10.0F)
        .setSoundType(SOUND_METAL)
        .setDescriptionId("blockIron");
    public static final Tile stoneSlab = new StoneSlabTile(43, true)
        .setTextureName("stone_slab")
        .setDestroyTime(2.0F)
        .setExplodeable(10.0F)
        .setSoundType(SOUND_STONE)
        .setDescriptionId("stoneSlab");
    public static final Tile stoneSlabHalf = new StoneSlabTile(44, false)
        .setTextureName("stone_slab")
        .setDestroyTime(2.0F)
        .setExplodeable(10.0F)
        .setSoundType(SOUND_STONE)
        .setDescriptionId("stoneSlab");
    public static final Tile redBrick = new Tile(45, Material.stone)
        .setTextureName("brick")
        .setDestroyTime(2.0F)
        .setExplodeable(10.0F)
        .setSoundType(SOUND_STONE)
        .setDescriptionId("brick");
    public static final Tile tnt = new TntTile(46).setTextureName("tnt").setDestroyTime(0.0F).setSoundType(SOUND_GRASS).setDescriptionId("tnt");
    public static final Tile bookshelf = new BookshelfTile(47).setTextureName("bookshelf").setDestroyTime(1.5F).setSoundType(SOUND_WOOD).setDescriptionId("bookshelf");
    public static final Tile mossStone = new Tile(48, Material.stone)
        .setTextureName("cobblestone_mossy")
        .setDestroyTime(2.0F)
        .setExplodeable(10.0F)
        .setSoundType(SOUND_STONE)
        .setDescriptionId("stoneMoss");
    public static final Tile obsidian = new ObsidianTile(49)
        .setTextureName("obsidian")
        .setDestroyTime(10.0F)
        .setExplodeable(2000.0F)
        .setSoundType(SOUND_STONE)
        .setDescriptionId("obsidian");
    public static final Tile torch = new TorchTile(50)
        .setTextureName("torch_on")
        .setDestroyTime(0.0F)
        .setLightEmission(0.9375F)
        .setSoundType(SOUND_WOOD)
        .setDescriptionId("torch")
        .sendTileData();
    public static final FireTile fire = (FireTile)new FireTile(51)
        .setTextureName("fire")
        .setDestroyTime(0.0F)
        .setLightEmission(1.0F)
        .setSoundType(SOUND_WOOD)
        .setDescriptionId("fire")
        .setNoMinedStat()
        .sendTileData();
    public static final Tile mobSpawner = new MobSpawnerTile(52)
        .setTextureName("mob_spawner")
        .setDestroyTime(5.0F)
        .setSoundType(SOUND_METAL)
        .setDescriptionId("mobSpawner")
        .setNoMinedStat();
    public static final Tile stairs_wood = new StairTile(53, wood).setDescriptionId("stairsWood").sendTileData();
    public static final Tile chest = new ChestTile(54).setTextureName("chest").setDestroyTime(2.5F).setSoundType(SOUND_WOOD).setDescriptionId("chest").sendTileData();
    public static final Tile redStoneDust = new RedStoneDustTile(55)
        .setTextureName("redstone_dust")
        .setDestroyTime(0.0F)
        .setSoundType(SOUND_NORMAL)
        .setDescriptionId("redstoneDust")
        .setNoMinedStat()
        .sendTileData();
    public static final Tile emeraldOre = new OreTile(56)
        .setTextureName("diamond_ore")
        .setDestroyTime(3.0F)
        .setExplodeable(5.0F)
        .setSoundType(SOUND_STONE)
        .setDescriptionId("oreDiamond");
    public static final Tile emeraldBlock = new MetalTile(57)
        .setTextureName("diamond_block")
        .setDestroyTime(5.0F)
        .setExplodeable(10.0F)
        .setSoundType(SOUND_METAL)
        .setDescriptionId("blockDiamond");
    public static final Tile workBench = new WorkbenchTile(58).setTextureName("crafting_table").setDestroyTime(2.5F).setSoundType(SOUND_WOOD).setDescriptionId("workbench");
    public static final Tile crops = new CropTile(59)
        .setTextureName("wheat")
        .setDestroyTime(0.0F)
        .setSoundType(SOUND_GRASS)
        .setDescriptionId("crops")
        .setNoMinedStat()
        .sendTileData();
    public static final Tile farmland = new FarmTile(60).setTextureName("farmland").setDestroyTime(0.6F).setSoundType(SOUND_GRAVEL).setDescriptionId("farmland");
    public static final Tile furnace = new FurnaceTile(61, false).setTextureName("furnace").setDestroyTime(3.5F).setSoundType(SOUND_STONE).setDescriptionId("furnace").sendTileData();
    public static final Tile furnace_lit = new FurnaceTile(62, true)
        .setTextureName("furnace")
        .setDestroyTime(3.5F)
        .setSoundType(SOUND_STONE)
        .setLightEmission(0.875F)
        .setDescriptionId("furnace")
        .sendTileData();
    public static final Tile sign = new SignTile(63, SignTileEntity.class, true)
        .setTextureName("planks_oak")
        .setDestroyTime(1.0F)
        .setSoundType(SOUND_WOOD)
        .setDescriptionId("sign")
        .setNoMinedStat()
        .sendTileData();
    public static final Tile door_wood = new DoorTile(64, Material.wood)
        .setTextureName("door_wood")
        .setDestroyTime(3.0F)
        .setSoundType(SOUND_WOOD)
        .setDescriptionId("doorWood")
        .setNoMinedStat()
        .sendTileData();
    public static final Tile ladder = new LadderTile(65).setTextureName("ladder").setDestroyTime(0.4F).setSoundType(SOUND_WOOD).setDescriptionId("ladder").sendTileData();
    public static final Tile rail = new RailTile(66, false).setTextureName("rail_normal").setDestroyTime(0.7F).setSoundType(SOUND_METAL).setDescriptionId("rail").sendTileData();
    public static final Tile stairs_stone = new StairTile(67, stoneBrick).setDescriptionId("stairsStone").sendTileData();
    public static final Tile wallSign = new SignTile(68, SignTileEntity.class, false)
        .setTextureName("planks_oak")
        .setDestroyTime(1.0F)
        .setSoundType(SOUND_WOOD)
        .setDescriptionId("sign")
        .setNoMinedStat()
        .sendTileData();
    public static final Tile lever = new LeverTile(69).setTextureName("lever").setDestroyTime(0.5F).setSoundType(SOUND_WOOD).setDescriptionId("lever").sendTileData();
    public static final Tile pressurePlate_stone;
    public static final Tile door_iron = new DoorTile(71, Material.metal)
        .setTextureName("door_iron")
        .setDestroyTime(5.0F)
        .setSoundType(SOUND_METAL)
        .setDescriptionId("doorIron")
        .setNoMinedStat()
        .sendTileData();
    public static final Tile pressurePlate_wood;
    public static final Tile redStoneOre = new RedStoneOreTile(73, false)
        .setTextureName("redstone_ore")
        .setDestroyTime(3.0F)
        .setExplodeable(5.0F)
        .setSoundType(SOUND_STONE)
        .setDescriptionId("oreRedstone")
        .sendTileData();
    public static final Tile redStoneOre_lit = new RedStoneOreTile(74, true)
        .setTextureName("redstone_ore")
        .setLightEmission(0.625F)
        .setDestroyTime(3.0F)
        .setExplodeable(5.0F)
        .setSoundType(SOUND_STONE)
        .setDescriptionId("oreRedstone")
        .sendTileData();
    public static final Tile notGate_off = new NotGateTile(75, false)
        .setTextureName("redstone_torch_off")
        .setDestroyTime(0.0F)
        .setSoundType(SOUND_WOOD)
        .setDescriptionId("notGate")
        .sendTileData();
    public static final Tile notGate_on = new NotGateTile(76, true)
        .setTextureName("redstone_torch_on")
        .setDestroyTime(0.0F)
        .setLightEmission(0.5F)
        .setSoundType(SOUND_WOOD)
        .setDescriptionId("notGate")
        .sendTileData();
    public static final Tile button;
    public static final Tile topSnow = new TopSnowTile(78).setTextureName("snow").setDestroyTime(0.1F).setSoundType(SOUND_CLOTH).setDescriptionId("snow");
    public static final Tile ice = new IceTile(79).setTextureName("ice").setDestroyTime(0.5F).setLightBlock(3).setSoundType(SOUND_GLASS).setDescriptionId("ice");
    public static final Tile snow = new SnowTile(80).setTextureName("snow").setDestroyTime(0.2F).setSoundType(SOUND_CLOTH).setDescriptionId("snow");
    public static final Tile cactus = new CactusTile(81).setTextureName("cactus").setDestroyTime(0.4F).setSoundType(SOUND_CLOTH).setDescriptionId("cactus");
    public static final Tile clay = new ClayTile(82).setTextureName("clay").setDestroyTime(0.6F).setSoundType(SOUND_GRAVEL).setDescriptionId("clay");
    public static final Tile reeds = new ReedTile(83).setTextureName("reeds").setDestroyTime(0.0F).setSoundType(SOUND_GRASS).setDescriptionId("reeds").setNoMinedStat();
    public static final Tile recordPlayer = new RecordPlayerTile(84)
        .setTextureName("jukebox")
        .setDestroyTime(2.0F)
        .setExplodeable(10.0F)
        .setSoundType(SOUND_STONE)
        .setDescriptionId("jukebox")
        .sendTileData();
    public static final Tile fence = new FenceTile(85)
        .setTextureName("planks_oak")
        .setDestroyTime(2.0F)
        .setExplodeable(5.0F)
        .setSoundType(SOUND_WOOD)
        .setDescriptionId("fence")
        .sendTileData();
    public static final Tile pumpkin = new PumpkinTile(86, false).setTextureName("pumpkin").setDestroyTime(1.0F).setSoundType(SOUND_WOOD).setDescriptionId("pumpkin").sendTileData();
    public static final Tile hellRock = new HellStoneTile(87).setTextureName("netherrack").setDestroyTime(0.4F).setSoundType(SOUND_STONE).setDescriptionId("hellrock");
    public static final Tile hellSand = new HellSandTile(88).setTextureName("soul_sand").setDestroyTime(0.5F).setSoundType(SOUND_SAND).setDescriptionId("hellsand");
    public static final Tile lightGem = new LightGemTile(89, Material.stone)
        .setTextureName("glowstone")
        .setDestroyTime(0.3F)
        .setSoundType(SOUND_GLASS)
        .setLightEmission(1.0F)
        .setDescriptionId("lightgem");
    public static final PortalTile portalTile = (PortalTile)new PortalTile(90)
        .setTextureName("portal")
        .setDestroyTime(-1.0F)
        .setSoundType(SOUND_GLASS)
        .setLightEmission(0.75F)
        .setDescriptionId("portal");
    public static final Tile litPumpkin = new PumpkinTile(91, true)
        .setTextureName("pumpkin")
        .setDestroyTime(1.0F)
        .setSoundType(SOUND_WOOD)
        .setLightEmission(1.0F)
        .setDescriptionId("litpumpkin")
        .sendTileData();
    public static final Tile cake = new CakeTile(92)
        .setTextureName("cake")
        .setDestroyTime(0.5F)
        .setSoundType(SOUND_CLOTH)
        .setDescriptionId("cake")
        .setNoMinedStat()
        .sendTileData();
    public static final Tile diode_off = new DiodeTile(93, false)
        .setTextureName("repeater")
        .setDestroyTime(0.0F)
        .setSoundType(SOUND_WOOD)
        .setDescriptionId("diode")
        .setNoMinedStat()
        .sendTileData();
    public static final Tile diode_on = new DiodeTile(94, true)
        .setTextureName("repeater")
        .setDestroyTime(0.0F)
        .setLightEmission(0.625F)
        .setSoundType(SOUND_WOOD)
        .setDescriptionId("diode")
        .setNoMinedStat()
        .sendTileData();
    public static final Tile lockedChest = new LockedChestTile(95)
        .setTextureName("chest")
        .setDestroyTime(0.0F)
        .setLightEmission(1.0F)
        .setSoundType(SOUND_WOOD)
        .setDescriptionId("lockedchest")
        .setTicking(true)
        .sendTileData();
    public static final Tile trapdoor = new TrapDoorTile(96, Material.wood)
        .setTextureName("trapdoor")
        .setDestroyTime(3.0F)
        .setSoundType(SOUND_WOOD)
        .setDescriptionId("trapdoor")
        .setNoMinedStat()
        .sendTileData();
    public static final Tile creamBrick = new CreamBrickTile(97)
        .setTextureName("brick_cream")
        .setDestroyTime(2.0F)
        .setExplodeable(10.0F)
        .setSoundType(SOUND_STONE)
        .setDescriptionId("brickCream")
        .sendTileData();
    public static final Tile scaffold = new ScaffoldTile(98)
        .setTextureName("scaffold")
        .setDestroyTime(1.0F)
        .setExplodeable(5.0F)
        .setSoundType(SOUND_METAL)
        .setDescriptionId("scaffold")
        .sendTileData();
    public static final Tile netting = new NettingTile(99)
        .setTextureName("netting")
        .setDestroyTime(0.2F)
        .setSoundType(SOUND_CLOTH)
        .setDescriptionId("netting")
        .sendTileData();
    public static final Tile window = new WindowTile(100)
        .setTextureName("window_pvc")
        .setDestroyTime(0.3F)
        .setSoundType(SOUND_GLASS)
        .setDescriptionId("windowPvc");
    public static final Tile deck = new DeckTile(101)
        .setTextureName("deck_boards")
        .setDestroyTime(1.0F)
        .setExplodeable(3.0F)
        .setSoundType(SOUND_WOOD)
        .setDescriptionId("deckBoards");
    protected Icon icon;
    private String textureName;
    public final int id;
    protected float destroySpeed;
    protected float explosionResistance;
    protected boolean unusedFlag = true;
    protected boolean minedStat = true;
    public double xx0;
    public double yy0;
    public double zz0;
    public double xx1;
    public double yy1;
    public double zz1;
    public Tile.SoundType soundType = SOUND_NORMAL;
    public float gravity = 1.0F;
    public final Material material;
    public float friction = 0.6F;
    private String descriptionId;

    /**
     * A copy of this block for drawing it on another thread: the same in every respect, sharing everything but its
     * shape. Drawing a block sets its shape (setShape, updateShape), and the game thread, which draws and collides with
     * the block itself, must not see another thread's shapes, nor that thread its. The copy is not registered anywhere;
     * only what it is given to draw sees it.
     */
    public Tile copyForThread() {
        try {
            return (Tile)super.clone();
        } catch (CloneNotSupportedException e) {
            throw new AssertionError(e);
        }
    }

    protected Tile(int id, Material material) {
        if (tiles[id] != null) {
            throw new IllegalArgumentException("Slot " + id + " is already occupied by " + tiles[id] + " when adding " + this);
        }

        this.material = material;
        tiles[id] = this;
        this.id = id;
        this.setShape(0.0F, 0.0F, 0.0F, 1.0F, 1.0F, 1.0F);
        solid[id] = this.isSolidRender();
        lightBlock[id] = this.isSolidRender() ? 255 : 0;
        transculent[id] = !material.blocksLight();
        isEntityTile[id] = false;
    }

    protected Tile sendTileData() {
        sendTileData[this.id] = true;
        return this;
    }

    protected void init() {
    }

    /**
     * Sets the name of this tile's texture: the file {@code /textures/blocks/<name>.png}. Tiles with more than one
     * texture derive the names of the others from it in {@link #registerIcons(IconRegister)}.
     */
    protected Tile setTextureName(String textureName) {
        this.textureName = textureName;
        return this;
    }

    public String getTextureName() {
        return this.textureName;
    }

    /**
     * Requests every texture this tile is drawn with from the block atlas. Called whenever the atlas is (re)built;
     * the icons returned stay valid across rebuilds.
     */
    public void registerIcons(IconRegister register) {
        this.icon = this.textureName != null ? register.registerIcon(this.textureName) : register.getMissingIcon();
    }

    /** Registers the icons of every tile. */
    public static void registerAllIcons(IconRegister register) {
        for (Tile tile : tiles) {
            if (tile != null) {
                tile.registerIcons(register);
            }
        }
    }

    protected Tile setSoundType(Tile.SoundType soundType) {
        this.soundType = soundType;
        return this;
    }

    protected Tile setLightBlock(int i) {
        lightBlock[this.id] = i;
        return this;
    }

    protected Tile setLightEmission(float f) {
        lightEmission[this.id] = (int)(15.0F * f);
        return this;
    }

    protected Tile setExplodeable(float explosionResistance) {
        this.explosionResistance = explosionResistance * 3.0F;
        return this;
    }

    public boolean isCubeShaped() {
        return true;
    }

    public int getRenderShape() {
        return 0;
    }

    protected Tile setDestroyTime(float destroySpeed) {
        this.destroySpeed = destroySpeed;
        if (this.explosionResistance < destroySpeed * 5.0F) {
            this.explosionResistance = destroySpeed * 5.0F;
        }

        return this;
    }

    protected Tile setNoDestroyTime() {
        this.setDestroyTime(-1.0F);
        return this;
    }

    public float getDestroySpeed() {
        return this.destroySpeed;
    }

    protected Tile setTicking(boolean tick) {
        shouldTick[this.id] = tick;
        return this;
    }

    public void setShape(float x0, float y0, float z0, float x1, float y1, float z1) {
        this.xx0 = x0;
        this.yy0 = y0;
        this.zz0 = z0;
        this.xx1 = x1;
        this.yy1 = y1;
        this.zz1 = z1;
    }

    public float getBrightness(LevelSource level, int x, int y, int z) {
        return level.getBrightness(x, y, z, ownEmission(this.id));
    }

    /**
     * The light a block gives off from its own place, 0 to 15, as the light engine has it: all of its light, but none for
     * a block whose light comes out of its glowing faces only ({@link #facedLight}).
     */
    public static int ownEmission(int id) {
        return facedLight[id] ? 0 : lightEmission[id];
    }

    /**
     * How strongly a face of this block, at x, y, z, shines by itself, 0 to 15: it is drawn fully lit whatever the light
     * around it, and blooms. A block that gives off light glows all over, as far as the emission maps of its textures
     * let it (see TextureAtlas): a torch only in its flame.
     */
    public int getGlow(LevelSource level, int x, int y, int z, int face) {
        return lightEmission[this.id];
    }

    /** As {@link #getGlow}, for a face of this block drawn as an item of this data: held, dropped or in a minecart. */
    public int getItemGlow(int face, int data) {
        return lightEmission[this.id];
    }

    /**
     * The light this block is drawn with where it faces the block at x, y, z, as a {@link LightColor}. A block that
     * gives off light from its own place is lit by at least its own; one whose light comes out of a face only, by the
     * light round it ({@link #facedLight}).
     */
    public int getLightColor(LevelSource level, int x, int y, int z) {
        return level.getLightColor(x, y, z, ownEmission(this.id));
    }

    public boolean shouldRenderFace(LevelSource level, int x, int y, int z, int face) {
        if (face == 0 && this.yy0 > 0.0) {
            return true;
        } else if (face == 1 && this.yy1 < 1.0) {
            return true;
        } else if (face == 2 && this.zz0 > 0.0) {
            return true;
        } else if (face == 3 && this.zz1 < 1.0) {
            return true;
        } else if (face == 4 && this.xx0 > 0.0) {
            return true;
        } else {
            return face == 5 && this.xx1 < 1.0 ? true : !level.isSolidRenderTile(x, y, z);
        }
    }

    public boolean hasSolidSide(LevelSource level, int x, int y, int z, int face) {
        return level.getMaterial(x, y, z).isSolid();
    }

    public Icon getTexture(LevelSource level, int x, int y, int z, int face) {
        return this.getTexture(face, level.getData(x, y, z));
    }

    public Icon getTexture(int face, int data) {
        return this.getTexture(face);
    }

    public Icon getTexture(int face) {
        return this.icon;
    }

    public AABB getTileAABB(Level level, int x, int y, int z) {
        return AABB.newTemp(x + this.xx0, y + this.yy0, z + this.zz0, x + this.xx1, y + this.yy1, z + this.zz1);
    }

    public void addAABBs(Level level, int x, int y, int z, AABB box, ArrayList<AABB> boxes) {
        AABB aabb = this.getAABB(level, x, y, z);
        if (aabb != null && box.intersects(aabb)) {
            boxes.add(aabb);
        }
    }

    public AABB getAABB(Level level, int x, int y, int z) {
        return AABB.newTemp(x + this.xx0, y + this.yy0, z + this.zz0, x + this.xx1, y + this.yy1, z + this.zz1);
    }

    public boolean isSolidRender() {
        return true;
    }

    public boolean mayPick(int data, boolean liquid) {
        return this.mayPick();
    }

    public boolean mayPick() {
        return true;
    }

    public void tick(Level level, int x, int y, int z, Random random) {
    }

    public void animateTick(Level level, int x, int y, int z, Random random) {
    }

    public void destroy(Level level, int x, int y, int z, int data) {
    }

    public void neighborChanged(Level level, int x, int y, int z, int type) {
    }

    public int getTickDelay() {
        return 10;
    }

    public void onPlace(Level level, int x, int y, int z) {
    }

    public void onRemove(Level level, int x, int y, int z) {
    }

    public int getResourceCount(Random random) {
        return 1;
    }

    public int getResource(int data, Random random) {
        return this.id;
    }

    public float getDestroyProgress(Player player) {
        if (this.destroySpeed < 0.0F) {
            return 0.0F;
        } else {
            return !player.canDestroy(this) ? 1.0F / this.destroySpeed / 100.0F : player.getDestroySpeed(this) / this.destroySpeed / 30.0F;
        }
    }

    public final void spawnResources(Level level, int x, int y, int z, int data) {
        this.spawnResources(level, x, y, z, data, 1.0F);
    }

    public void spawnResources(Level level, int x, int y, int z, int data, float odds) {
        if (!level.isOnline) {
            int count = this.getResourceCount(level.random);

            for (int i = 0; i < count; i++) {
                if (!(level.random.nextFloat() > odds)) {
                    int type = this.getResource(data, level.random);
                    if (type > 0) {
                        this.popResource(level, x, y, z, new ItemInstance(type, 1, this.getSpawnResourcesAuxValue(data)));
                    }
                }
            }
        }
    }

    protected void popResource(Level level, int x, int y, int z, ItemInstance itemInstance) {
        if (!level.isOnline) {
            float s = 0.7F;
            double xo = level.random.nextFloat() * s + (1.0F - s) * 0.5;
            double yo = level.random.nextFloat() * s + (1.0F - s) * 0.5;
            double zo = level.random.nextFloat() * s + (1.0F - s) * 0.5;
            ItemEntity item = new ItemEntity(level, x + xo, y + yo, z + zo, itemInstance);
            item.throwTime = 10;
            level.addEntity(item);
        }
    }

    protected int getSpawnResourcesAuxValue(int data) {
        return 0;
    }

    public float getExplosionResistance(Entity source) {
        return this.explosionResistance / 5.0F;
    }

    public HitResult clip(Level level, int xt, int yt, int zt, Vec3 a, Vec3 b) {
        this.updateShape(level, xt, yt, zt);
        a = a.add(-xt, -yt, -zt);
        b = b.add(-xt, -yt, -zt);
        Vec3 xh0 = a.clipX(b, this.xx0);
        Vec3 xh1 = a.clipX(b, this.xx1);
        Vec3 yh0 = a.clipY(b, this.yy0);
        Vec3 yh1 = a.clipY(b, this.yy1);
        Vec3 zh0 = a.clipZ(b, this.zz0);
        Vec3 zh1 = a.clipZ(b, this.zz1);
        if (!this.containsX(xh0)) {
            xh0 = null;
        }

        if (!this.containsX(xh1)) {
            xh1 = null;
        }

        if (!this.containsY(yh0)) {
            yh0 = null;
        }

        if (!this.containsY(yh1)) {
            yh1 = null;
        }

        if (!this.containsZ(zh0)) {
            zh0 = null;
        }

        if (!this.containsZ(zh1)) {
            zh1 = null;
        }

        Vec3 closest = null;
        if (xh0 != null && (closest == null || a.distanceTo(xh0) < a.distanceTo(closest))) {
            closest = xh0;
        }

        if (xh1 != null && (closest == null || a.distanceTo(xh1) < a.distanceTo(closest))) {
            closest = xh1;
        }

        if (yh0 != null && (closest == null || a.distanceTo(yh0) < a.distanceTo(closest))) {
            closest = yh0;
        }

        if (yh1 != null && (closest == null || a.distanceTo(yh1) < a.distanceTo(closest))) {
            closest = yh1;
        }

        if (zh0 != null && (closest == null || a.distanceTo(zh0) < a.distanceTo(closest))) {
            closest = zh0;
        }

        if (zh1 != null && (closest == null || a.distanceTo(zh1) < a.distanceTo(closest))) {
            closest = zh1;
        }

        if (closest == null) {
            return null;
        }

        byte face = -1;
        if (closest == xh0) {
            face = 4;
        }

        if (closest == xh1) {
            face = 5;
        }

        if (closest == yh0) {
            face = 0;
        }

        if (closest == yh1) {
            face = 1;
        }

        if (closest == zh0) {
            face = 2;
        }

        if (closest == zh1) {
            face = 3;
        }

        return new HitResult(xt, yt, zt, face, closest.add(xt, yt, zt));
    }

    private boolean containsX(Vec3 v) {
        return v == null ? false : v.y >= this.yy0 && v.y <= this.yy1 && v.z >= this.zz0 && v.z <= this.zz1;
    }

    private boolean containsY(Vec3 v) {
        return v == null ? false : v.x >= this.xx0 && v.x <= this.xx1 && v.z >= this.zz0 && v.z <= this.zz1;
    }

    private boolean containsZ(Vec3 v) {
        return v == null ? false : v.x >= this.xx0 && v.x <= this.xx1 && v.y >= this.yy0 && v.y <= this.yy1;
    }

    public void wasExploded(Level level, int x, int y, int z) {
    }

    public int getRenderLayer() {
        return 0;
    }

    public boolean mayPlace(Level level, int x, int y, int z, int face) {
        return this.mayPlace(level, x, y, z);
    }

    public boolean mayPlace(Level level, int x, int y, int z) {
        int t = level.getTile(x, y, z);
        return t == 0 || tiles[t].material.isReplaceable();
    }

    public boolean use(Level level, int x, int y, int z, Player player) {
        return false;
    }

    public void stepOn(Level level, int x, int y, int z, Entity entity) {
    }

    public void setPlacedOnFace(Level level, int x, int y, int z, int face) {
    }

    public void attack(Level level, int x, int y, int z, Player player) {
    }

    public void handleEntityInside(Level level, int x, int y, int z, Entity e, Vec3 current) {
    }

    public void updateShape(LevelSource level, int x, int y, int z) {
    }

    public int getColor(int data) {
        return 16777215;
    }

    public int getColor(LevelSource level, int x, int y, int z) {
        return 16777215;
    }

    public boolean getSignal(LevelSource level, int x, int y, int z, int dir) {
        return false;
    }

    public boolean isSignalSource() {
        return false;
    }

    public void entityInside(Level level, int x, int y, int z, Entity entity) {
    }

    public boolean getDirectSignal(Level level, int x, int y, int z, int dir) {
        return false;
    }

    public void updateDefaultShape() {
    }

    public void playerDestroy(Level level, Player player, int x, int y, int z, int data) {
        player.awardStat(Stats.blockMined[this.id], 1);
        this.spawnResources(level, x, y, z, data);
    }

    public boolean canSurvive(Level level, int x, int y, int z) {
        return true;
    }

    public void setPlacedBy(Level level, int x, int y, int z, Mob by) {
    }

    public Tile setDescriptionId(String id) {
        this.descriptionId = "tile." + id;
        return this;
    }

    public String getName() {
        return I18n.get(this.getDescriptionId() + ".name");
    }

    public String getDescriptionId() {
        return this.descriptionId;
    }

    public void triggerEvent(Level level, int x, int y, int z, int b0, int b1) {
    }

    public boolean hasMinedStat() {
        return this.minedStat;
    }

    protected Tile setNoMinedStat() {
        this.minedStat = false;
        return this;
    }

    public int getPistonReaction() {
        return this.material.getPistonReaction();
    }

    static {
        pressurePlate_stone = new PressurePlateTile(70, PressurePlateTile.Sensitivity.mobs, Material.stone)
            .setTextureName(rock.getTextureName())
            .setDestroyTime(0.5F)
            .setSoundType(SOUND_STONE)
            .setDescriptionId("pressurePlate")
            .sendTileData();
        pressurePlate_wood = new PressurePlateTile(72, PressurePlateTile.Sensitivity.everything, Material.wood)
            .setTextureName(wood.getTextureName())
            .setDestroyTime(0.5F)
            .setSoundType(SOUND_WOOD)
            .setDescriptionId("pressurePlate")
            .sendTileData();
        button = new ButtonTile(77).setTextureName(rock.getTextureName()).setDestroyTime(0.5F).setSoundType(SOUND_STONE).setDescriptionId("button").sendTileData();
        Item.items[cloth.id] = new ClothTileItem(cloth.id - 256).setDescriptionId("cloth");
        Item.items[treeTrunk.id] = new TreeTileItem(treeTrunk.id - 256).setDescriptionId("log");
        Item.items[stoneSlabHalf.id] = new StoneSlabTileItem(stoneSlabHalf.id - 256).setDescriptionId("stoneSlab");
        Item.items[sapling.id] = new SaplingTileItem(sapling.id - 256).setDescriptionId("sapling");
        Item.items[leaves.id] = new LeafTileItem(leaves.id - 256).setDescriptionId("leaves");
        Item.items[pistonBase.id] = new PistonItem(pistonBase.id - 256);
        Item.items[pistonStickyBase.id] = new PistonItem(pistonStickyBase.id - 256);

        for (int i = 0; i < 256; i++) {
            if (tiles[i] != null && Item.items[i] == null) {
                Item.items[i] = new TileItem(i - 256);
                tiles[i].init();
            }
        }

        transculent[0] = true;
        Stats.initTileStats();
    }

    public static class SoundType {
        public final String name;
        public final float volume;
        public final float pitch;

        public SoundType(String name, float volume, float pitch) {
            this.name = name;
            this.volume = volume;
            this.pitch = pitch;
        }

        public float getVolume() {
            return this.volume;
        }

        public float getPitch() {
            return this.pitch;
        }

        public String getBreakSound() {
            return "step." + this.name;
        }

        public String getStepSound() {
            return "step." + this.name;
        }
    }
}
