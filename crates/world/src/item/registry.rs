//! `Item.items`: every item, built in the order of `Item`'s static fields, then the block items `Tile`'s static block
//! makes.
//!
//! Java's two classes could start in either order (whichever the game touched first), each finishing the other's
//! start on the way. The ids never overlap (items are 256 and up, block items below), so the result is the same; the
//! registry builds `Item`'s chain first.

use super::armor::ArmorItem;
use super::bed::BedItem;
use super::block::BlockItem;
use super::block_planter::BlockPlanterItem;
use super::boat::BoatItem;
use super::bow::BowItem;
use super::bowl_food::BowlFoodItem;
use super::bucket::BucketItem;
use super::cloth_block::ClothBlockItem;
use super::coal::CoalItem;
use super::door::DoorItem;
use super::dye_powder::{DyePowderItem, TEXTURE_COLORS};
use super::egg::EggItem;
use super::fishing_rod::FishingRodItem;
use super::flint_and_steel::FlintAndSteelItem;
use super::food::FoodItem;
use super::hatchet::HatchetItem;
use super::hoe::HoeItem;
use super::leaf_block::LeafBlockItem;
use super::map::MapItem;
use super::minecart::MinecartItem;
use super::painting::PaintingItem;
use super::pickaxe::PickaxeItem;
use super::piston::PistonItem;
use super::recording::RecordingItem;
use super::red_stone::RedStoneItem;
use super::saddle::SaddleItem;
use super::sapling_block::SaplingBlockItem;
use super::seed::SeedItem;
use super::shears::ShearsItem;
use super::shovel::ShovelItem;
use super::sign::SignItem;
use super::snowball::SnowballItem;
use super::stackable_food::StackableFoodItem;
use super::stone_slab_block::StoneSlabBlockItem;
use super::tree_block::TreeBlockItem;
use super::weapon::WeaponItem;
use super::{Item, ItemProps, Tier};
use crate::block::{Icon, blocks};
use crate::ids::block as tile;
use crate::material;
use std::sync::LazyLock;

/// `Item.items`: 32000 slots, most of them empty.
pub struct ItemRegistry {
    items: Vec<Option<Box<dyn Item>>>,
}

static REGISTRY: LazyLock<ItemRegistry> = LazyLock::new(ItemRegistry::build);

/// The item registry, built on first use.
pub fn items() -> &'static ItemRegistry {
    &REGISTRY
}

impl ItemRegistry {
    /// The length of `Item.items`.
    pub const SIZE: usize = 32000;

    /// `Item.items[id]`. Java threw for an id outside the array; this answers `None`.
    pub fn get(&self, id: i32) -> Option<&dyn Item> {
        self.items.get(usize::try_from(id).ok()?)?.as_deref()
    }

    /// The item with this id. Panics if there is none.
    pub fn item(&self, id: i32) -> &dyn Item {
        match self.get(id) {
            Some(item) => item,
            None => panic!("no item with id {id}"),
        }
    }

    /// Every item, by id.
    pub fn iter(&self) -> impl Iterator<Item = &dyn Item> {
        self.items.iter().filter_map(|i| i.as_deref())
    }

    fn build() -> ItemRegistry {
        let mut r = ItemRegistry { items: std::iter::repeat_with(|| None).take(Self::SIZE).collect() };
        register_items(&mut r);
        register_block_items(&mut r);
        r
    }

    /// `new X(...)` followed by its chain of setters, then `items[id] = this`. Java printed `CONFLICT @ n` and
    /// replaced the item when the slot was taken; nothing in b1.7.3 does that, so here it is a bug.
    fn add<I: Item>(&mut self, item: I, chain: impl FnOnce(ItemProps) -> ItemProps) {
        let item = with_chain(item, chain);
        self.insert(item);
    }

    fn insert<I: Item>(&mut self, item: I) {
        let id = item.props().id as usize;
        assert!(self.items[id].is_none(), "CONFLICT @ {}", id as i32 - 256);
        self.items[id] = Some(Box::new(item));
    }
}

fn with_chain<I: Item>(mut item: I, chain: impl FnOnce(ItemProps) -> ItemProps) -> I {
    let props = chain(item.props().clone());
    *item.props_mut() = props;
    item
}

/// `registerIcons` building a name: `base + suffix`. Icon names are static, so the name is leaked; this happens a
/// fixed number of times, once, when the registry is built.
fn icon(base: Option<&'static str>, suffix: &str) -> Icon {
    let base = base.map_or_else(|| "null".to_owned(), str::to_owned);
    Icon::new(Box::leak(format!("{base}{suffix}").into_boxed_str()))
}

/// The texture name and the description id: the chain almost every item has.
fn named(texture: &'static str, description: &'static str) -> impl FnOnce(ItemProps) -> ItemProps {
    move |p| p.set_texture_name(texture).set_description_id(description)
}

/// `Item`'s static fields, then its static block.
fn register_items(r: &mut ItemRegistry) {
    use Tier::*;

    r.add(ShovelItem::new(0, Iron), named("iron_shovel", "shovelIron"));
    r.add(PickaxeItem::new(1, Iron), named("iron_pickaxe", "pickaxeIron"));
    r.add(HatchetItem::new(2, Iron), named("iron_axe", "hatchetIron"));
    r.add(FlintAndSteelItem::new(3), named("flint_and_steel", "flintAndSteel"));
    r.add(FoodItem::new(4, 4, false), named("apple", "apple"));
    r.add(BowItem::new(5), named("bow", "bow"));
    r.add(PlainItem::new(6), named("arrow", "arrow"));
    r.add(CoalItem::new(7), named("coal", "coal"));
    r.add(PlainItem::new(8), named("diamond", "emerald"));
    r.add(PlainItem::new(9), named("iron_ingot", "ingotIron"));
    r.add(PlainItem::new(10), named("gold_ingot", "ingotGold"));
    r.add(WeaponItem::new(11, Iron), named("iron_sword", "swordIron"));
    r.add(WeaponItem::new(12, Wood), named("wood_sword", "swordWood"));
    r.add(ShovelItem::new(13, Wood), named("wood_shovel", "shovelWood"));
    r.add(PickaxeItem::new(14, Wood), named("wood_pickaxe", "pickaxeWood"));
    r.add(HatchetItem::new(15, Wood), named("wood_axe", "hatchetWood"));
    r.add(WeaponItem::new(16, Stone), named("stone_sword", "swordStone"));
    r.add(ShovelItem::new(17, Stone), named("stone_shovel", "shovelStone"));
    r.add(PickaxeItem::new(18, Stone), named("stone_pickaxe", "pickaxeStone"));
    r.add(HatchetItem::new(19, Stone), named("stone_axe", "hatchetStone"));
    r.add(WeaponItem::new(20, Emerald), named("diamond_sword", "swordDiamond"));
    r.add(ShovelItem::new(21, Emerald), named("diamond_shovel", "shovelDiamond"));
    r.add(PickaxeItem::new(22, Emerald), named("diamond_pickaxe", "pickaxeDiamond"));
    r.add(HatchetItem::new(23, Emerald), named("diamond_axe", "hatchetDiamond"));
    r.add(PlainItem::new(24), |p| p.set_texture_name("stick").hand_equipped().set_description_id("stick"));
    r.add(PlainItem::new(25), named("bowl", "bowl"));
    r.add(BowlFoodItem::new(26, 10), named("mushroom_stew", "mushroomStew"));
    r.add(WeaponItem::new(27, Gold), named("gold_sword", "swordGold"));
    r.add(ShovelItem::new(28, Gold), named("gold_shovel", "shovelGold"));
    r.add(PickaxeItem::new(29, Gold), named("gold_pickaxe", "pickaxeGold"));
    r.add(HatchetItem::new(30, Gold), named("gold_axe", "hatchetGold"));
    r.add(PlainItem::new(31), named("string", "string"));
    r.add(PlainItem::new(32), named("feather", "feather"));
    r.add(PlainItem::new(33), named("gunpowder", "sulphur"));
    r.add(HoeItem::new(34, Wood), named("wood_hoe", "hoeWood"));
    r.add(HoeItem::new(35, Stone), named("stone_hoe", "hoeStone"));
    r.add(HoeItem::new(36, Iron), named("iron_hoe", "hoeIron"));
    r.add(HoeItem::new(37, Emerald), named("diamond_hoe", "hoeDiamond"));
    r.add(HoeItem::new(38, Gold), named("gold_hoe", "hoeGold"));
    // 39, the seeds, comes in the static block below.
    r.add(PlainItem::new(40), named("wheat", "wheat"));
    r.add(FoodItem::new(41, 5, false), named("bread", "bread"));
    let armor: [(&str, &str, i32, i32); 5] = [
        ("leather", "Cloth", 0, 0),
        ("chainmail", "Chain", 1, 1),
        ("iron", "Iron", 2, 2),
        ("diamond", "Diamond", 3, 3),
        ("gold", "Gold", 1, 4),
    ];
    let pieces = ["helmet", "chestplate", "leggings", "boots"];
    for (i, (texture, description, tier, render_index)) in armor.into_iter().enumerate() {
        for (slot, piece) in pieces.into_iter().enumerate() {
            let n = 42 + i as i32 * 4 + slot as i32;
            let texture: &'static str = Box::leak(format!("{texture}_{piece}").into_boxed_str());
            let description = format!("{piece}{description}");
            r.add(ArmorItem::new(n, tier, render_index, slot as i32), |p| {
                p.set_texture_name(texture).set_description_id(&description)
            });
        }
    }
    r.add(PlainItem::new(62), named("flint", "flint"));
    r.add(FoodItem::new(63, 3, true), named("porkchop_raw", "porkchopRaw"));
    r.add(FoodItem::new(64, 8, true), named("porkchop_cooked", "porkchopCooked"));
    r.add(PaintingItem::new(65), named("painting", "painting"));
    r.add(FoodItem::new(66, 42, false), named("apple_golden", "appleGold"));
    r.add(SignItem::new(67), named("sign", "sign"));
    r.add(DoorItem::new(68, &material::WOOD), named("door_wood", "doorWood"));
    r.add(BucketItem::new(69, 0), named("bucket_empty", "bucket"));
    // 70 and 71, the water and lava buckets, come in the static block below.
    r.add(MinecartItem::new(72, 0), named("minecart_normal", "minecart"));
    r.add(SaddleItem::new(73), named("saddle", "saddle"));
    r.add(DoorItem::new(74, &material::METAL), named("door_iron", "doorIron"));
    r.add(RedStoneItem::new(75), named("redstone_dust", "redstone"));
    r.add(SnowballItem::new(76), named("snowball", "snowball"));
    r.add(BoatItem::new(77), named("boat", "boat"));
    r.add(PlainItem::new(78), named("leather", "leather"));
    let bucket_empty = crate::ids::item::BUCKET_EMPTY;
    r.add(BucketItem::new(79, -1), |p| {
        p.set_texture_name("bucket_milk").set_description_id("milk").set_crafting_remaining_item(bucket_empty)
    });
    r.add(PlainItem::new(80), named("brick", "brick"));
    r.add(PlainItem::new(81), named("clay_ball", "clay"));
    r.add(BlockPlanterItem::new(82, tile::REEDS), named("reeds", "reeds"));
    r.add(PlainItem::new(83), named("paper", "paper"));
    r.add(PlainItem::new(84), named("book_normal", "book"));
    r.add(PlainItem::new(85), named("slimeball", "slimeball"));
    r.add(MinecartItem::new(86, 1), named("minecart_chest", "minecartChest"));
    r.add(MinecartItem::new(87, 2), named("minecart_furnace", "minecartFurnace"));
    r.add(EggItem::new(88), named("egg", "egg"));
    r.add(PlainItem::new(89), named("compass", "compass"));
    let mut rod = with_chain(FishingRodItem::new(90), named("fishing_rod", "fishingRod"));
    rod.icon = icon(rod.props().texture_name, "_uncast");
    rod.icon_cast = icon(rod.props().texture_name, "_cast");
    r.insert(rod);
    r.add(PlainItem::new(91), named("clock", "clock"));
    r.add(PlainItem::new(92), named("glowstone_dust", "yellowDust"));
    r.add(FoodItem::new(93, 2, false), named("fish_raw", "fishRaw"));
    r.add(FoodItem::new(94, 5, false), named("fish_cooked", "fishCooked"));
    let mut dye = with_chain(DyePowderItem::new(95), named("dye_powder", "dyePowder"));
    for (i, colour) in TEXTURE_COLORS.into_iter().enumerate() {
        dye.icons[i] = icon(dye.props().texture_name, &format!("_{colour}"));
    }
    r.insert(dye);
    r.add(PlainItem::new(96), |p| p.set_texture_name("bone").set_description_id("bone").hand_equipped());
    r.add(PlainItem::new(97), |p| p.set_texture_name("sugar").set_description_id("sugar").hand_equipped());
    r.add(BlockPlanterItem::new(98, tile::CAKE), |p| {
        p.set_max_stack_size(1).set_texture_name("cake").set_description_id("cake")
    });
    r.add(BedItem::new(99), |p| p.set_max_stack_size(1).set_texture_name("bed").set_description_id("bed"));
    r.add(BlockPlanterItem::new(100, tile::DIODE_OFF), named("repeater", "diode"));
    r.add(StackableFoodItem::new(101, 1, false, 8), named("cookie", "cookie"));
    r.add(MapItem::new(102), named("map_filled", "map"));
    r.add(ShearsItem::new(103), named("shears", "shears"));
    r.add(RecordingItem::new(2000, "13"), named("record_13", "record"));
    r.add(RecordingItem::new(2001, "cat"), named("record_cat", "record"));

    // Item's static block. Stats.initItemStats() followed it (`crate::stats::Stats::build`).
    r.add(SeedItem::new(39, tile::CROPS), named("seeds_wheat", "seeds"));
    r.add(BucketItem::new(70, tile::WATER), |p| {
        p.set_texture_name("bucket_water").set_description_id("bucketWater").set_crafting_remaining_item(bucket_empty)
    });
    r.add(BucketItem::new(71, tile::LAVA), |p| {
        p.set_texture_name("bucket_lava").set_description_id("bucketLava").set_crafting_remaining_item(bucket_empty)
    });
}

/// The end of `Tile`'s static block: the block items with classes of their own, then a `TileItem` for every other
/// block. (`tiles[i].init()`, which ran for each of those, only mattered to fire, whose constructor fills its odds
/// here.) Stats.initTileStats() followed it (`crate::stats::Stats::build`).
fn register_block_items(r: &mut ItemRegistry) {
    r.add(ClothBlockItem::new(tile::CLOTH - 256), |p| p.set_description_id("cloth"));
    r.add(TreeBlockItem::new(tile::TREE_TRUNK - 256), |p| p.set_description_id("log"));
    r.add(StoneSlabBlockItem::new(tile::STONE_SLAB_HALF - 256), |p| p.set_description_id("stoneSlab"));
    r.add(SaplingBlockItem::new(tile::SAPLING - 256), |p| p.set_description_id("sapling"));
    r.add(LeafBlockItem::new(tile::LEAVES - 256), |p| p.set_description_id("leaves"));
    r.insert(PistonItem::new(tile::PISTON_BASE - 256));
    r.insert(PistonItem::new(tile::PISTON_STICKY_BASE - 256));
    for i in 0..256 {
        if blocks().get(i).is_some() && r.items[i as usize].is_none() {
            r.insert(BlockItem::new(i - 256));
        }
    }
}

/// A `new Item(n)`: an item with no class of its own (arrows, ingots, sticks and the rest).
pub struct PlainItem {
    props: ItemProps,
}

impl PlainItem {
    pub fn new(n: i32) -> Self {
        PlainItem { props: ItemProps::new(n) }
    }
}

impl Item for PlainItem {
    super::item_props!();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::item as ids;

    #[test]
    fn counts_and_ids() {
        let r = items();
        // 104 items from the chain (0-103), two records, and one block item for each of the 101 blocks.
        assert_eq!(r.iter().filter(|i| i.id() >= 256).count(), 106);
        assert_eq!(r.iter().filter(|i| i.id() < 256).count(), 101);
        assert!(r.get(0).is_none());
        assert_eq!(r.item(ids::RECORD_02).get_texture_name(), Some("record_cat"));
        assert!(r.get(-1).is_none() && r.get(32000).is_none());
    }

    #[test]
    fn constructor_values() {
        let r = items();
        assert_eq!(r.item(ids::BOOTS_GOLD).get_max_damage(), (13 * 3) << 1);
        assert_eq!(r.item(ids::HELMET_CLOTH).get_texture_name(), Some("leather_helmet"));
        assert_eq!(r.item(ids::CHESTPLATE_CHAIN).get_description_id(), Some("item.chestplateChain".to_owned()));
        assert_eq!(r.item(ids::MILK).get_crafting_remaining_item().map(|i| i.id()), Some(ids::BUCKET_EMPTY));
        assert_eq!(r.item(ids::FISHING_ROD).get_icon(0).name, "fishing_rod_uncast");
        assert_eq!(r.item(ids::DYE_POWDER).get_icon(12).name, "dye_powder_light_blue");
        // PrimeCraft's ClothTile.getTexture no longer inverts the data, so the white wool item shows black wool.
        assert_eq!(r.item(tile::CLOTH).get_icon(0).name, "wool_colored_black");
        assert_eq!(r.item(tile::PISTON_BASE).get_description_id(), Some("tile.pistonBase".to_owned()));
        assert!(r.item(tile::PISTON_ARM).get_description_id().is_none());
    }
}
