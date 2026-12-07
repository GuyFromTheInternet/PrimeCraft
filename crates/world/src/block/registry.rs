//! `Tile.tiles` and `Tile`'s static per-id arrays: every block, built once in `Tile`'s static order.
//!
//! [`blocks()`] is the registry. It is built on first use and never changes, so it is shared by every level and
//! thread. Hot paths read the per-id arrays ([`BlockRegistry::light_block`] and the rest) directly; they are what
//! Java's static arrays held after `Tile`'s static initialiser ran.

use super::bed::BedBlock;
use super::bookshelf::BookshelfBlock;
use super::bush::BushBlock;
use super::button::ButtonBlock;
use super::cactus::CactusBlock;
use super::cake::CakeBlock;
use super::chest::ChestBlock;
use super::clay::ClayBlock;
use super::cloth::ClothBlock;
use super::cream_brick::CreamBrickBlock;
use super::crop::CropBlock;
use super::dead_bush::DeadBushBlock;
use super::deck::DeckBlock;
use super::detector_rail::DetectorRailBlock;
use super::diode::DiodeBlock;
use super::dirt::DirtBlock;
use super::dispenser::DispenserBlock;
use super::door::DoorBlock;
use super::farm::FarmBlock;
use super::fence::FenceBlock;
use super::fire::FireBlock;
use super::furnace::FurnaceBlock;
use super::glass::GlassBlock;
use super::grass::GrassBlock;
use super::gravel::GravelBlock;
use super::hell_sand::HellSandBlock;
use super::hell_stone::HellStoneBlock;
use super::ice::IceBlock;
use super::ladder::LadderBlock;
use super::leaf::LeafBlock;
use super::lever::LeverBlock;
use super::light_gem::LightGemBlock;
use super::liquid_block_dynamic::LiquidBlockDynamic;
use super::liquid_block_static::LiquidBlockStatic;
use super::locked_chest::LockedChestBlock;
use super::metal::MetalBlock;
use super::mob_spawner::MobSpawnerBlock;
use super::mushroom::MushroomBlock;
use super::music::MusicBlock;
use super::netting::NettingBlock;
use super::not_gate::NotGateBlock;
use super::obsidian::ObsidianBlock;
use super::ore::OreBlock;
use super::piston_arm::PistonArmBlock;
use super::piston_base::PistonBaseBlock;
use super::piston_piece::PistonPieceBlock;
use super::portal::PortalBlock;
use super::pressure_plate::{PressurePlateBlock, Sensitivity};
use super::pumpkin::PumpkinBlock;
use super::rail::RailBlock;
use super::record_player::RecordPlayerBlock;
use super::red_stone_dust::RedStoneDustBlock;
use super::red_stone_ore::RedStoneOreBlock;
use super::reed::ReedBlock;
use super::sand::SandBlock;
use super::sand_stone::SandStoneBlock;
use super::sapling::SaplingBlock;
use super::scaffold::ScaffoldBlock;
use super::sign::SignBlock;
use super::snow::SnowBlock;
use super::sound_type as sound;
use super::sponge::SpongeBlock;
use super::stair::StairBlock;
use super::stone::StoneBlock;
use super::stone_slab::StoneSlabBlock;
use super::tall_grass::TallGrassBlock;
use super::tnt::TntBlock;
use super::top_snow::TopSnowBlock;
use super::torch::TorchBlock;
use super::trap_door::TrapDoorBlock;
use super::tree::TreeBlock;
use super::web::WebBlock;
use super::window::WindowBlock;
use super::workbench::WorkbenchBlock;
use super::{Block, BlockProps, PlainBlock};
use crate::material::{self, Material};
use std::sync::LazyLock;

/// Every block and the static per-id arrays of `Tile`. See the module docs.
pub struct BlockRegistry {
    tiles: Vec<Option<Box<dyn Block>>>,
    /// Ids in the order Java built them.
    order: Vec<i32>,
    /// `Tile.shouldTick`.
    pub should_tick: [bool; 256],
    /// `Tile.solid`.
    pub solid: [bool; 256],
    /// `Tile.isEntityTile`.
    pub is_entity_tile: [bool; 256],
    /// `Tile.lightBlock`.
    pub light_block: [i32; 256],
    /// `Tile.transculent`.
    pub translucent: [bool; 256],
    /// `Tile.lightEmission`.
    pub light_emission: [i32; 256],
    /// `Tile.facedLight` (PrimeCraft).
    pub faced_light: [bool; 256],
    /// `Tile.sendTileData`.
    pub send_tile_data: [bool; 256],
    /// Each id's material, air for ids without a block: `Level.getMaterial` without the virtual call.
    pub material: [&'static Material; 256],
}

static REGISTRY: LazyLock<BlockRegistry> = LazyLock::new(BlockRegistry::build);

/// The block registry, built on first use.
#[inline]
pub fn blocks() -> &'static BlockRegistry {
    &REGISTRY
}

impl BlockRegistry {
    /// `Tile.tiles[id]`: the block with this id, if there is one. Ids outside 0-255 have none.
    #[inline]
    pub fn get(&self, id: i32) -> Option<&dyn Block> {
        self.tiles.get(id as usize)?.as_deref()
    }

    /// `Tile.tiles[id]` where Java assumed there was a block. Panics where Java would have thrown a
    /// `NullPointerException`.
    #[inline]
    pub fn block(&self, id: i32) -> &dyn Block {
        match self.get(id) {
            Some(b) => b,
            None => panic!("no block with id {id}"),
        }
    }

    /// Every block, in id order.
    pub fn iter(&self) -> impl Iterator<Item = &dyn Block> {
        self.tiles.iter().filter_map(|t| t.as_deref())
    }

    /// The ids in the order Java built the blocks: by id, except that the pressure plates and the button came last,
    /// from `Tile`'s static block.
    pub fn static_order(&self) -> &[i32] {
        &self.order
    }

    fn build() -> BlockRegistry {
        let mut r = BlockRegistry {
            tiles: (0..256).map(|_| None).collect(),
            order: Vec::with_capacity(102),
            should_tick: [false; 256],
            solid: [false; 256],
            is_entity_tile: [false; 256],
            light_block: [0; 256],
            translucent: [false; 256],
            light_emission: [0; 256],
            faced_light: [false; 256],
            send_tile_data: [false; 256],
            material: [&material::AIR; 256],
        };
        register_all(&mut r);
        // `transculent[0] = true` at the end of the static block: air lets light through.
        r.translucent[0] = true;
        r
    }

    /// Registers a block after applying the static chain's setters to it, as `new X(id).setA().setB()` did.
    fn add<B: Block>(&mut self, mut block: B, chain: impl FnOnce(BlockProps) -> BlockProps) {
        let props = chain(block.props().clone());
        *block.props_mut() = props;
        let p = block.props();
        let id = p.id as usize;
        assert!(self.tiles[id].is_none(), "Slot {id} is already occupied");
        self.should_tick[id] = p.should_tick;
        self.solid[id] = p.solid;
        self.is_entity_tile[id] = p.is_entity_tile;
        self.light_block[id] = p.light_block;
        self.translucent[id] = p.translucent;
        self.light_emission[id] = p.light_emission;
        self.faced_light[id] = p.faced_light;
        self.send_tile_data[id] = p.send_tile_data;
        self.material[id] = p.material;
        self.order.push(id as i32);
        self.tiles[id] = Some(Box::new(block));
    }
}

/// `Tile`'s static chain, block by block, then its static block's three late blocks.
fn register_all(r: &mut BlockRegistry) {
    use crate::ids::block as ids;
    use material as m;

    r.add(StoneBlock::new(1), |p| {
        p.set_texture_name("stone")
            .set_destroy_time(1.5)
            .set_explodeable(10.0)
            .set_sound_type(&sound::STONE)
            .set_description_id("stone")
    });
    r.add(GrassBlock::new(2), |p| {
        p.set_texture_name("grass").set_destroy_time(0.6).set_sound_type(&sound::GRASS).set_description_id("grass")
    });
    r.add(DirtBlock::new(3), |p| {
        p.set_texture_name("dirt").set_destroy_time(0.5).set_sound_type(&sound::GRAVEL).set_description_id("dirt")
    });
    r.add(PlainBlock::new(4, &m::STONE), |p| {
        p.set_texture_name("cobblestone")
            .set_destroy_time(2.0)
            .set_explodeable(10.0)
            .set_sound_type(&sound::STONE)
            .set_description_id("stonebrick")
    });
    r.add(PlainBlock::new(5, &m::WOOD), |p| {
        p.set_texture_name("planks_oak")
            .set_destroy_time(2.0)
            .set_explodeable(5.0)
            .set_sound_type(&sound::WOOD)
            .set_description_id("wood")
            .send_tile_data()
    });
    r.add(SaplingBlock::new(6), |p| {
        p.set_texture_name("sapling")
            .set_destroy_time(0.0)
            .set_sound_type(&sound::GRASS)
            .set_description_id("sapling")
            .send_tile_data()
    });
    r.add(PlainBlock::new(7, &m::STONE), |p| {
        p.set_texture_name("bedrock")
            .set_no_destroy_time()
            .set_explodeable(6000000.0)
            .set_sound_type(&sound::STONE)
            .set_description_id("bedrock")
            .set_no_mined_stat()
    });
    r.add(LiquidBlockDynamic::new(8, &m::WATER), |p| {
        p.set_texture_name("water")
            .set_destroy_time(100.0)
            .set_light_block(3)
            .set_description_id("water")
            .set_no_mined_stat()
            .send_tile_data()
    });
    r.add(LiquidBlockStatic::new(9, &m::WATER), |p| {
        p.set_texture_name("water")
            .set_destroy_time(100.0)
            .set_light_block(3)
            .set_description_id("water")
            .set_no_mined_stat()
            .send_tile_data()
    });
    r.add(LiquidBlockDynamic::new(10, &m::LAVA), |p| {
        p.set_texture_name("lava")
            .set_destroy_time(0.0)
            .set_light_emission(1.0)
            .set_light_block(255)
            .set_description_id("lava")
            .set_no_mined_stat()
            .send_tile_data()
    });
    r.add(LiquidBlockStatic::new(11, &m::LAVA), |p| {
        p.set_texture_name("lava")
            .set_destroy_time(100.0)
            .set_light_emission(1.0)
            .set_light_block(255)
            .set_description_id("lava")
            .set_no_mined_stat()
            .send_tile_data()
    });
    r.add(SandBlock::new(12), |p| {
        p.set_texture_name("sand").set_destroy_time(0.5).set_sound_type(&sound::SAND).set_description_id("sand")
    });
    r.add(GravelBlock::new(13), |p| {
        p.set_texture_name("gravel").set_destroy_time(0.6).set_sound_type(&sound::GRAVEL).set_description_id("gravel")
    });
    for (id, texture, description) in
        [(14, "gold_ore", "oreGold"), (15, "iron_ore", "oreIron"), (16, "coal_ore", "oreCoal")]
    {
        r.add(OreBlock::new(id), |p| {
            p.set_texture_name(texture)
                .set_destroy_time(3.0)
                .set_explodeable(5.0)
                .set_sound_type(&sound::STONE)
                .set_description_id(description)
        });
    }
    r.add(TreeBlock::new(17), |p| {
        p.set_texture_name("log")
            .set_destroy_time(2.0)
            .set_sound_type(&sound::WOOD)
            .set_description_id("log")
            .send_tile_data()
    });
    r.add(LeafBlock::new(18), |p| {
        p.set_texture_name("leaves")
            .set_destroy_time(0.2)
            .set_light_block(1)
            .set_sound_type(&sound::GRASS)
            .set_description_id("leaves")
            .set_no_mined_stat()
            .send_tile_data()
    });
    r.add(SpongeBlock::new(19), |p| {
        p.set_texture_name("sponge").set_destroy_time(0.6).set_sound_type(&sound::GRASS).set_description_id("sponge")
    });
    r.add(GlassBlock::new(20, &m::GLASS, false), |p| {
        p.set_texture_name("glass").set_destroy_time(0.3).set_sound_type(&sound::GLASS).set_description_id("glass")
    });
    r.add(OreBlock::new(21), |p| {
        p.set_texture_name("lapis_ore")
            .set_destroy_time(3.0)
            .set_explodeable(5.0)
            .set_sound_type(&sound::STONE)
            .set_description_id("oreLapis")
    });
    r.add(PlainBlock::new(22, &m::STONE), |p| {
        p.set_texture_name("lapis_block")
            .set_destroy_time(3.0)
            .set_explodeable(5.0)
            .set_sound_type(&sound::STONE)
            .set_description_id("blockLapis")
    });
    r.add(DispenserBlock::new(23), |p| {
        p.set_texture_name("dispenser")
            .set_destroy_time(3.5)
            .set_sound_type(&sound::STONE)
            .set_description_id("dispenser")
            .send_tile_data()
    });
    r.add(SandStoneBlock::new(24), |p| {
        p.set_texture_name("sandstone")
            .set_sound_type(&sound::STONE)
            .set_destroy_time(0.8)
            .set_description_id("sandStone")
    });
    r.add(MusicBlock::new(25), |p| {
        p.set_texture_name("noteblock").set_destroy_time(0.8).set_description_id("musicBlock").send_tile_data()
    });
    r.add(BedBlock::new(26), |p| {
        p.set_texture_name("bed").set_destroy_time(0.2).set_description_id("bed").set_no_mined_stat().send_tile_data()
    });
    r.add(RailBlock::new(27, true), |p| {
        p.set_texture_name("rail_golden")
            .set_destroy_time(0.7)
            .set_sound_type(&sound::METAL)
            .set_description_id("goldenRail")
            .send_tile_data()
    });
    r.add(DetectorRailBlock::new(28), |p| {
        p.set_texture_name("rail_detector")
            .set_destroy_time(0.7)
            .set_sound_type(&sound::METAL)
            .set_description_id("detectorRail")
            .send_tile_data()
    });
    r.add(PistonBaseBlock::new(29, true), |p| {
        p.set_texture_name("piston").set_description_id("pistonStickyBase").send_tile_data()
    });
    r.add(WebBlock::new(30), |p| {
        p.set_texture_name("web").set_light_block(1).set_destroy_time(4.0).set_description_id("web")
    });
    r.add(TallGrassBlock::new(31), |p| {
        p.set_destroy_time(0.0).set_sound_type(&sound::GRASS).set_description_id("tallgrass")
    });
    r.add(DeadBushBlock::new(32), |p| {
        p.set_texture_name("deadbush")
            .set_destroy_time(0.0)
            .set_sound_type(&sound::GRASS)
            .set_description_id("deadbush")
    });
    r.add(PistonBaseBlock::new(33, false), |p| {
        p.set_texture_name("piston").set_description_id("pistonBase").send_tile_data()
    });
    r.add(PistonArmBlock::new(34), |p| p.set_texture_name("piston").send_tile_data());
    r.add(ClothBlock::new(), |p| {
        p.set_destroy_time(0.8).set_sound_type(&sound::CLOTH).set_description_id("cloth").send_tile_data()
    });
    r.add(PistonPieceBlock::new(36), |p| p.set_texture_name("piston_side"));
    r.add(BushBlock::new(37), |p| {
        p.set_texture_name("flower_dandelion")
            .set_destroy_time(0.0)
            .set_sound_type(&sound::GRASS)
            .set_description_id("flower")
    });
    r.add(BushBlock::new(38), |p| {
        p.set_texture_name("flower_rose").set_destroy_time(0.0).set_sound_type(&sound::GRASS).set_description_id("rose")
    });
    r.add(MushroomBlock::new(39), |p| {
        p.set_texture_name("mushroom_brown")
            .set_destroy_time(0.0)
            .set_sound_type(&sound::GRASS)
            .set_light_emission(0.125)
            .set_description_id("mushroom")
    });
    r.add(MushroomBlock::new(40), |p| {
        p.set_texture_name("mushroom_red")
            .set_destroy_time(0.0)
            .set_sound_type(&sound::GRASS)
            .set_description_id("mushroom")
    });
    r.add(MetalBlock::new(41), |p| {
        p.set_texture_name("gold_block")
            .set_destroy_time(3.0)
            .set_explodeable(10.0)
            .set_sound_type(&sound::METAL)
            .set_description_id("blockGold")
    });
    r.add(MetalBlock::new(42), |p| {
        p.set_texture_name("iron_block")
            .set_destroy_time(5.0)
            .set_explodeable(10.0)
            .set_sound_type(&sound::METAL)
            .set_description_id("blockIron")
    });
    for (id, full) in [(43, true), (44, false)] {
        r.add(StoneSlabBlock::new(id, full), |p| {
            p.set_texture_name("stone_slab")
                .set_destroy_time(2.0)
                .set_explodeable(10.0)
                .set_sound_type(&sound::STONE)
                .set_description_id("stoneSlab")
        });
    }
    r.add(PlainBlock::new(45, &m::STONE), |p| {
        p.set_texture_name("brick")
            .set_destroy_time(2.0)
            .set_explodeable(10.0)
            .set_sound_type(&sound::STONE)
            .set_description_id("brick")
    });
    r.add(TntBlock::new(46), |p| {
        p.set_texture_name("tnt").set_destroy_time(0.0).set_sound_type(&sound::GRASS).set_description_id("tnt")
    });
    r.add(BookshelfBlock::new(47), |p| {
        p.set_texture_name("bookshelf")
            .set_destroy_time(1.5)
            .set_sound_type(&sound::WOOD)
            .set_description_id("bookshelf")
    });
    r.add(PlainBlock::new(48, &m::STONE), |p| {
        p.set_texture_name("cobblestone_mossy")
            .set_destroy_time(2.0)
            .set_explodeable(10.0)
            .set_sound_type(&sound::STONE)
            .set_description_id("stoneMoss")
    });
    r.add(ObsidianBlock::new(49), |p| {
        p.set_texture_name("obsidian")
            .set_destroy_time(10.0)
            .set_explodeable(2000.0)
            .set_sound_type(&sound::STONE)
            .set_description_id("obsidian")
    });
    r.add(TorchBlock::new(50), |p| {
        p.set_texture_name("torch_on")
            .set_destroy_time(0.0)
            .set_light_emission(0.9375)
            .set_sound_type(&sound::WOOD)
            .set_description_id("torch")
            .send_tile_data()
    });
    r.add(FireBlock::new(51), |p| {
        p.set_texture_name("fire")
            .set_destroy_time(0.0)
            .set_light_emission(1.0)
            .set_sound_type(&sound::WOOD)
            .set_description_id("fire")
            .set_no_mined_stat()
            .send_tile_data()
    });
    r.add(MobSpawnerBlock::new(52), |p| {
        p.set_texture_name("mob_spawner")
            .set_destroy_time(5.0)
            .set_sound_type(&sound::METAL)
            .set_description_id("mobSpawner")
            .set_no_mined_stat()
    });
    let stairs_wood = StairBlock::new(53, r.block(ids::WOOD));
    r.add(stairs_wood, |p| p.set_description_id("stairsWood").send_tile_data());
    r.add(ChestBlock::new(54), |p| {
        p.set_texture_name("chest")
            .set_destroy_time(2.5)
            .set_sound_type(&sound::WOOD)
            .set_description_id("chest")
            .send_tile_data()
    });
    r.add(RedStoneDustBlock::new(55), |p| {
        p.set_texture_name("redstone_dust")
            .set_destroy_time(0.0)
            .set_sound_type(&sound::NORMAL)
            .set_description_id("redstoneDust")
            .set_no_mined_stat()
            .send_tile_data()
    });
    r.add(OreBlock::new(56), |p| {
        p.set_texture_name("diamond_ore")
            .set_destroy_time(3.0)
            .set_explodeable(5.0)
            .set_sound_type(&sound::STONE)
            .set_description_id("oreDiamond")
    });
    r.add(MetalBlock::new(57), |p| {
        p.set_texture_name("diamond_block")
            .set_destroy_time(5.0)
            .set_explodeable(10.0)
            .set_sound_type(&sound::METAL)
            .set_description_id("blockDiamond")
    });
    r.add(WorkbenchBlock::new(58), |p| {
        p.set_texture_name("crafting_table")
            .set_destroy_time(2.5)
            .set_sound_type(&sound::WOOD)
            .set_description_id("workbench")
    });
    r.add(CropBlock::new(59), |p| {
        p.set_texture_name("wheat")
            .set_destroy_time(0.0)
            .set_sound_type(&sound::GRASS)
            .set_description_id("crops")
            .set_no_mined_stat()
            .send_tile_data()
    });
    r.add(FarmBlock::new(60), |p| {
        p.set_texture_name("farmland")
            .set_destroy_time(0.6)
            .set_sound_type(&sound::GRAVEL)
            .set_description_id("farmland")
    });
    r.add(FurnaceBlock::new(61, false), |p| {
        p.set_texture_name("furnace")
            .set_destroy_time(3.5)
            .set_sound_type(&sound::STONE)
            .set_description_id("furnace")
            .send_tile_data()
    });
    r.add(FurnaceBlock::new(62, true), |p| {
        p.set_texture_name("furnace")
            .set_destroy_time(3.5)
            .set_sound_type(&sound::STONE)
            .set_light_emission(0.875)
            .set_description_id("furnace")
            .send_tile_data()
    });
    r.add(SignBlock::new(63, true), |p| {
        p.set_texture_name("planks_oak")
            .set_destroy_time(1.0)
            .set_sound_type(&sound::WOOD)
            .set_description_id("sign")
            .set_no_mined_stat()
            .send_tile_data()
    });
    r.add(DoorBlock::new(64, &m::WOOD, "door_wood_lower", "door_wood_upper"), |p| {
        p.set_texture_name("door_wood")
            .set_destroy_time(3.0)
            .set_sound_type(&sound::WOOD)
            .set_description_id("doorWood")
            .set_no_mined_stat()
            .send_tile_data()
    });
    r.add(LadderBlock::new(65), |p| {
        p.set_texture_name("ladder")
            .set_destroy_time(0.4)
            .set_sound_type(&sound::WOOD)
            .set_description_id("ladder")
            .send_tile_data()
    });
    r.add(RailBlock::new(66, false), |p| {
        p.set_texture_name("rail_normal")
            .set_destroy_time(0.7)
            .set_sound_type(&sound::METAL)
            .set_description_id("rail")
            .send_tile_data()
    });
    let stairs_stone = StairBlock::new(67, r.block(ids::STONE_BRICK));
    r.add(stairs_stone, |p| p.set_description_id("stairsStone").send_tile_data());
    r.add(SignBlock::new(68, false), |p| {
        p.set_texture_name("planks_oak")
            .set_destroy_time(1.0)
            .set_sound_type(&sound::WOOD)
            .set_description_id("sign")
            .set_no_mined_stat()
            .send_tile_data()
    });
    r.add(LeverBlock::new(69), |p| {
        p.set_texture_name("lever")
            .set_destroy_time(0.5)
            .set_sound_type(&sound::WOOD)
            .set_description_id("lever")
            .send_tile_data()
    });
    r.add(DoorBlock::new(71, &m::METAL, "door_iron_lower", "door_iron_upper"), |p| {
        p.set_texture_name("door_iron")
            .set_destroy_time(5.0)
            .set_sound_type(&sound::METAL)
            .set_description_id("doorIron")
            .set_no_mined_stat()
            .send_tile_data()
    });
    r.add(RedStoneOreBlock::new(73, false), |p| {
        p.set_texture_name("redstone_ore")
            .set_destroy_time(3.0)
            .set_explodeable(5.0)
            .set_sound_type(&sound::STONE)
            .set_description_id("oreRedstone")
            .send_tile_data()
    });
    r.add(RedStoneOreBlock::new(74, true), |p| {
        p.set_texture_name("redstone_ore")
            .set_light_emission(0.625)
            .set_destroy_time(3.0)
            .set_explodeable(5.0)
            .set_sound_type(&sound::STONE)
            .set_description_id("oreRedstone")
            .send_tile_data()
    });
    r.add(NotGateBlock::new(75, false), |p| {
        p.set_texture_name("redstone_torch_off")
            .set_destroy_time(0.0)
            .set_sound_type(&sound::WOOD)
            .set_description_id("notGate")
            .send_tile_data()
    });
    r.add(NotGateBlock::new(76, true), |p| {
        p.set_texture_name("redstone_torch_on")
            .set_destroy_time(0.0)
            .set_light_emission(0.5)
            .set_sound_type(&sound::WOOD)
            .set_description_id("notGate")
            .send_tile_data()
    });
    r.add(TopSnowBlock::new(78), |p| {
        p.set_texture_name("snow").set_destroy_time(0.1).set_sound_type(&sound::CLOTH).set_description_id("snow")
    });
    r.add(IceBlock::new(79), |p| {
        p.set_texture_name("ice")
            .set_destroy_time(0.5)
            .set_light_block(3)
            .set_sound_type(&sound::GLASS)
            .set_description_id("ice")
    });
    r.add(SnowBlock::new(80), |p| {
        p.set_texture_name("snow").set_destroy_time(0.2).set_sound_type(&sound::CLOTH).set_description_id("snow")
    });
    r.add(CactusBlock::new(81), |p| {
        p.set_texture_name("cactus").set_destroy_time(0.4).set_sound_type(&sound::CLOTH).set_description_id("cactus")
    });
    r.add(ClayBlock::new(82), |p| {
        p.set_texture_name("clay").set_destroy_time(0.6).set_sound_type(&sound::GRAVEL).set_description_id("clay")
    });
    r.add(ReedBlock::new(83), |p| {
        p.set_texture_name("reeds")
            .set_destroy_time(0.0)
            .set_sound_type(&sound::GRASS)
            .set_description_id("reeds")
            .set_no_mined_stat()
    });
    r.add(RecordPlayerBlock::new(84), |p| {
        p.set_texture_name("jukebox")
            .set_destroy_time(2.0)
            .set_explodeable(10.0)
            .set_sound_type(&sound::STONE)
            .set_description_id("jukebox")
            .send_tile_data()
    });
    r.add(FenceBlock::new(85), |p| {
        p.set_texture_name("planks_oak")
            .set_destroy_time(2.0)
            .set_explodeable(5.0)
            .set_sound_type(&sound::WOOD)
            .set_description_id("fence")
            .send_tile_data()
    });
    r.add(PumpkinBlock::new(86, false), |p| {
        p.set_texture_name("pumpkin")
            .set_destroy_time(1.0)
            .set_sound_type(&sound::WOOD)
            .set_description_id("pumpkin")
            .send_tile_data()
    });
    r.add(HellStoneBlock::new(87), |p| {
        p.set_texture_name("netherrack")
            .set_destroy_time(0.4)
            .set_sound_type(&sound::STONE)
            .set_description_id("hellrock")
    });
    r.add(HellSandBlock::new(88), |p| {
        p.set_texture_name("soul_sand")
            .set_destroy_time(0.5)
            .set_sound_type(&sound::SAND)
            .set_description_id("hellsand")
    });
    r.add(LightGemBlock::new(89, &m::STONE), |p| {
        p.set_texture_name("glowstone")
            .set_destroy_time(0.3)
            .set_sound_type(&sound::GLASS)
            .set_light_emission(1.0)
            .set_description_id("lightgem")
    });
    r.add(PortalBlock::new(90), |p| {
        p.set_texture_name("portal")
            .set_destroy_time(-1.0)
            .set_sound_type(&sound::GLASS)
            .set_light_emission(0.75)
            .set_description_id("portal")
    });
    r.add(PumpkinBlock::new(91, true), |p| {
        p.set_texture_name("pumpkin")
            .set_destroy_time(1.0)
            .set_sound_type(&sound::WOOD)
            .set_light_emission(1.0)
            .set_description_id("litpumpkin")
            .send_tile_data()
    });
    r.add(CakeBlock::new(92), |p| {
        p.set_texture_name("cake")
            .set_destroy_time(0.5)
            .set_sound_type(&sound::CLOTH)
            .set_description_id("cake")
            .set_no_mined_stat()
            .send_tile_data()
    });
    r.add(DiodeBlock::new(93, false), |p| {
        p.set_texture_name("repeater")
            .set_destroy_time(0.0)
            .set_sound_type(&sound::WOOD)
            .set_description_id("diode")
            .set_no_mined_stat()
            .send_tile_data()
    });
    r.add(DiodeBlock::new(94, true), |p| {
        p.set_texture_name("repeater")
            .set_destroy_time(0.0)
            .set_light_emission(0.625)
            .set_sound_type(&sound::WOOD)
            .set_description_id("diode")
            .set_no_mined_stat()
            .send_tile_data()
    });
    r.add(LockedChestBlock::new(95), |p| {
        p.set_texture_name("chest")
            .set_destroy_time(0.0)
            .set_light_emission(1.0)
            .set_sound_type(&sound::WOOD)
            .set_description_id("lockedchest")
            .set_ticking(true)
            .send_tile_data()
    });
    r.add(TrapDoorBlock::new(96, &m::WOOD), |p| {
        p.set_texture_name("trapdoor")
            .set_destroy_time(3.0)
            .set_sound_type(&sound::WOOD)
            .set_description_id("trapdoor")
            .set_no_mined_stat()
            .send_tile_data()
    });
    r.add(CreamBrickBlock::new(97), |p| {
        p.set_texture_name("brick_cream")
            .set_destroy_time(2.0)
            .set_explodeable(10.0)
            .set_sound_type(&sound::STONE)
            .set_description_id("brickCream")
            .send_tile_data()
    });
    r.add(ScaffoldBlock::new(98), |p| {
        p.set_texture_name("scaffold")
            .set_destroy_time(1.0)
            .set_explodeable(5.0)
            .set_sound_type(&sound::METAL)
            .set_description_id("scaffold")
            .send_tile_data()
    });
    r.add(NettingBlock::new(99), |p| {
        p.set_texture_name("netting")
            .set_destroy_time(0.2)
            .set_sound_type(&sound::CLOTH)
            .set_description_id("netting")
            .send_tile_data()
    });
    r.add(WindowBlock::new(100), |p| {
        p.set_texture_name("window_pvc")
            .set_destroy_time(0.3)
            .set_sound_type(&sound::GLASS)
            .set_description_id("windowPvc")
    });
    r.add(DeckBlock::new(101), |p| {
        p.set_texture_name("deck_boards")
            .set_destroy_time(1.0)
            .set_explodeable(3.0)
            .set_sound_type(&sound::WOOD)
            .set_description_id("deckBoards")
    });

    // `Tile`'s static block: the two pressure plates and the button take the stone's and the planks' texture names.
    let stone_texture = r.block(ids::ROCK).props().texture_name.expect("stone has a texture");
    let wood_texture = r.block(ids::WOOD).props().texture_name.expect("planks have a texture");
    r.add(PressurePlateBlock::new(70, Sensitivity::Mobs, &m::STONE), |p| {
        p.set_texture_name(stone_texture)
            .set_destroy_time(0.5)
            .set_sound_type(&sound::STONE)
            .set_description_id("pressurePlate")
            .send_tile_data()
    });
    r.add(PressurePlateBlock::new(72, Sensitivity::Everything, &m::WOOD), |p| {
        p.set_texture_name(wood_texture)
            .set_destroy_time(0.5)
            .set_sound_type(&sound::WOOD)
            .set_description_id("pressurePlate")
            .send_tile_data()
    });
    r.add(ButtonBlock::new(77), |p| {
        p.set_texture_name(stone_texture)
            .set_destroy_time(0.5)
            .set_sound_type(&sound::STONE)
            .set_description_id("button")
            .send_tile_data()
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::block as ids;

    #[test]
    fn every_id_is_filled() {
        let r = blocks();
        for id in 1..ids::COUNT {
            assert_eq!(r.get(id).map(|b| b.id()), Some(id), "id {id}");
        }
        assert!(r.get(0).is_none());
        assert!(r.get(ids::COUNT).is_none());
        assert!(r.get(-1).is_none());
        assert!(r.get(256).is_none());
        assert_eq!(r.static_order().len(), 101);
    }

    #[test]
    fn constructor_quirks() {
        let r = blocks();
        // Slabs: `fullSize` is false inside the `Tile` constructor.
        assert!(!r.solid[ids::STONE_SLAB as usize] && !r.solid[ids::STONE_SLAB_HALF as usize]);
        assert_eq!(r.light_block[ids::STONE_SLAB as usize], 255);
        // Leaves: `allowSame` is false inside the `Tile` constructor, so solid, and then lightBlock 1.
        assert!(r.solid[ids::LEAVES as usize]);
        assert_eq!(r.light_block[ids::LEAVES as usize], 1);
        assert!(r.translucent[0]);
        assert_eq!(r.light_emission[ids::TORCH as usize], 14);
        assert!(r.faced_light[ids::LIT_PUMPKIN as usize] && r.faced_light[ids::FURNACE_LIT as usize]);
    }
}
