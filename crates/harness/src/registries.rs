//! Looks blocks, items and entity types up by name (Java: `Registries`).
//!
//! Names ignore case, spaces and underscores, and may be the translation key ("oreGold"), the English name ("Gold
//! Ore") or the texture name ("gold_ore"); numeric ids work too.

use crate::args::parse_java_int;
use crate::harness_exception::{HResult, HarnessException};
use pc_world::block::blocks;
use pc_world::item::{ItemStack, items};
use pc_world::locale::language::Language;
use std::collections::HashMap;
use std::sync::LazyLock;

/// Names to ids, keeping the first id each name was given.
#[derive(Default)]
struct Names {
    map: HashMap<String, i32>,
}

impl Names {
    fn put(&mut self, name: Option<&str>, id: i32) {
        if let Some(name) = name {
            let k = key(name);
            if !k.is_empty() {
                self.map.entry(k).or_insert(id);
            }
        }
    }

    fn get(&self, name: &str) -> Option<i32> {
        self.map.get(&key(name)).copied()
    }
}

/// English, which Java's `getName()` read the names from (the harness's game is in English).
static ENGLISH: LazyLock<Language> = LazyLock::new(Language::new);

/// `Tile.getName()` and `Item.getName()`: the English name of a description id.
pub fn english_name(description_id: Option<&str>) -> Option<String> {
    let id = description_id?;
    Some(ENGLISH.get_element(&format!("{id}.name")).to_string())
}

static BLOCK_NAMES: LazyLock<Names> = LazyLock::new(|| {
    let mut names = Names::default();
    names.put(Some("air"), 0);
    for tile in blocks().iter() {
        names.put(strip(tile.get_description_id()), tile.id());
    }
    for tile in blocks().iter() {
        names.put(english_name(tile.get_description_id()).as_deref(), tile.id());
        names.put(tile.get_texture_name(), tile.id());
    }
    names
});

static ITEM_NAMES: LazyLock<Names> = LazyLock::new(|| {
    let mut names = Names::default();
    for pass in 0..2 {
        for id in 256..items_len() {
            let Some(item) = items().get(id) else { continue };
            let description = item.get_description_id();
            if pass == 0 {
                names.put(strip(description.as_deref()), id);
            } else {
                names.put(english_name(description.as_deref()).as_deref(), id);
                names.put(item.get_texture_name(), id);
            }
        }
    }
    names
});

fn items_len() -> i32 {
    pc_world::item::registry::ItemRegistry::SIZE as i32
}

/// A name as the maps keep it: lower case, letters and digits only.
pub fn key(name: &str) -> String {
    name.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

/// A description id without its "tile." or "item." prefix.
fn strip(description_id: Option<&str>) -> Option<&str> {
    let d = description_id?;
    Some(match d.find('.') {
        Some(dot) => &d[dot + 1..],
        None => d,
    })
}

fn parse_data(s: &str, spec: &str) -> HResult<i32> {
    parse_java_int(s).ok_or_else(|| HarnessException(format!("Bad data value in '{spec}'")))
}

/// Splits "name:data" at its last colon (not a leading one).
fn split_data(spec: &str) -> HResult<(&str, i32)> {
    match spec.rfind(':') {
        Some(colon) if colon > 0 => Ok((&spec[..colon], parse_data(&spec[colon + 1..], spec)?)),
        _ => Ok((spec, 0)),
    }
}

/// Parses "name", "id", "name:data" or "id:data" into (id, data).
pub fn parse_block(spec: &str) -> HResult<(i32, i32)> {
    let (name, data) = split_data(spec)?;
    Ok((block_id(name)?, data))
}

pub fn block_id(name: &str) -> HResult<i32> {
    let id = match parse_java_int(name) {
        Some(id) => Some(id),
        None => BLOCK_NAMES.get(name),
    };
    match id {
        Some(id) if (0..=255).contains(&id) && (id == 0 || blocks().get(id).is_some()) => Ok(id),
        _ => Err(HarnessException(format!("Unknown block '{name}'; 'list blocks' shows them"))),
    }
}

/// An item stack from "name[:data]" or "id[:data]"; item names are tried before block names.
pub fn parse_item(spec: &str, count: i32) -> HResult<ItemStack> {
    let (name, data) = split_data(spec)?;
    let id = match parse_java_int(name) {
        Some(id) => id,
        None => ITEM_NAMES
            .get(name)
            .or_else(|| BLOCK_NAMES.get(name))
            .ok_or_else(|| HarnessException(format!("Unknown item '{name}'; 'list items' shows them")))?,
    };
    if id <= 0 || id >= items_len() || items().get(id).is_none() {
        return Err(HarnessException(format!("No item with id {id}")));
    }
    Ok(ItemStack::new(id, count, data))
}

pub fn block_name(id: i32) -> String {
    if id == 0 {
        return "air".into();
    }
    match blocks().get(id) {
        Some(tile) if id > 0 && id < 256 => strip(tile.get_description_id()).unwrap_or("null").to_string(),
        _ => format!("unknown#{id}"),
    }
}

/// A stack's item name with its data value, as `give` and `hold` accept it.
pub fn item_type_name(item: &ItemStack) -> String {
    let name = if item.id > 0 && item.id < items_len() && items().get(item.id).is_some() {
        strip(item.get_description_id().as_deref()).unwrap_or("null").to_string()
    } else {
        format!("unknown#{}", item.id)
    };
    if item.get_aux_value() != 0 { format!("{name}:{}", item.get_aux_value()) } else { name }
}

/// A stack described in full: name, data, count and id; "empty" for no stack.
pub fn item_name(item: Option<&ItemStack>) -> String {
    match item {
        None => "empty".into(),
        Some(item) => format!("{} x{} (id {})", item_type_name(item), item.count, item.id),
    }
}

/// Each block's Java class (`Tile.tiles[id].getClass().getSimpleName()`), from the `new X(id, ...)` of Tile.java's
/// static fields.
const TILE_CLASSES: &[(i32, &str)] = &[
    (1, "StoneTile"),
    (2, "GrassTile"),
    (3, "DirtTile"),
    (4, "Tile"),
    (5, "Tile"),
    (6, "Sapling"),
    (7, "Tile"),
    (8, "LiquidTileDynamic"),
    (9, "LiquidTileStatic"),
    (10, "LiquidTileDynamic"),
    (11, "LiquidTileStatic"),
    (12, "SandTile"),
    (13, "GravelTile"),
    (14, "OreTile"),
    (15, "OreTile"),
    (16, "OreTile"),
    (17, "TreeTile"),
    (18, "LeafTile"),
    (19, "Sponge"),
    (20, "GlassTile"),
    (21, "OreTile"),
    (22, "Tile"),
    (23, "DispenserTile"),
    (24, "SandStoneTile"),
    (25, "MusicTile"),
    (26, "BedTile"),
    (27, "RailTile"),
    (28, "DetectorRailTile"),
    (29, "PistonBaseTile"),
    (30, "WebTile"),
    (31, "TallGrass"),
    (32, "DeadBush"),
    (33, "PistonBaseTile"),
    (34, "PistonArmTile"),
    (36, "PistonPieceTile"),
    (37, "Bush"),
    (38, "Bush"),
    (39, "Mushroom"),
    (40, "Mushroom"),
    (41, "MetalTile"),
    (42, "MetalTile"),
    (43, "StoneSlabTile"),
    (44, "StoneSlabTile"),
    (45, "Tile"),
    (46, "TntTile"),
    (47, "BookshelfTile"),
    (48, "Tile"),
    (49, "ObsidianTile"),
    (50, "TorchTile"),
    (51, "FireTile"),
    (52, "MobSpawnerTile"),
    (53, "StairTile"),
    (54, "ChestTile"),
    (55, "RedStoneDustTile"),
    (56, "OreTile"),
    (57, "MetalTile"),
    (58, "WorkbenchTile"),
    (59, "CropTile"),
    (60, "FarmTile"),
    (61, "FurnaceTile"),
    (62, "FurnaceTile"),
    (63, "SignTile"),
    (64, "DoorTile"),
    (65, "LadderTile"),
    (66, "RailTile"),
    (67, "StairTile"),
    (68, "SignTile"),
    (69, "LeverTile"),
    (71, "DoorTile"),
    (73, "RedStoneOreTile"),
    (74, "RedStoneOreTile"),
    (75, "NotGateTile"),
    (76, "NotGateTile"),
    (78, "TopSnowTile"),
    (79, "IceTile"),
    (80, "SnowTile"),
    (81, "CactusTile"),
    (82, "ClayTile"),
    (83, "ReedTile"),
    (84, "RecordPlayerTile"),
    (85, "FenceTile"),
    (86, "PumpkinTile"),
    (87, "HellStoneTile"),
    (88, "HellSandTile"),
    (89, "LightGemTile"),
    (90, "PortalTile"),
    (91, "PumpkinTile"),
    (92, "CakeTile"),
    (93, "DiodeTile"),
    (94, "DiodeTile"),
    (95, "LockedChestTile"),
    (96, "TrapDoorTile"),
    (97, "CreamBrickTile"),
    (98, "ScaffoldTile"),
    (99, "NettingTile"),
    (100, "WindowTile"),
    (101, "DeckTile"),
];

/// The Java class a block was made with, as `block` prints it.
pub fn block_class(id: i32) -> &'static str {
    TILE_CLASSES.iter().find(|(i, _)| *i == id).map_or("Tile", |(_, c)| c)
}

/// An entity's Java class (`getClass().getName()`): the class the Java game made it with. `local` marks the player
/// the harness drives, b1.7.3's `LocalPlayer`; any other player is a `RemotePlayer`, as the Java harness's
/// non-player characters were.
pub fn entity_class(kind: pc_world::entity::EntityKind, local: bool) -> &'static str {
    use pc_world::entity::EntityKind as K;
    match kind {
        K::Item => "net.minecraft.world.entity.item.ItemEntity",
        K::Painting => "net.minecraft.world.entity.Painting",
        K::Arrow => "net.minecraft.world.entity.projectile.Arrow",
        K::Snowball => "net.minecraft.world.entity.projectile.Snowball",
        K::ThrownEgg => "net.minecraft.world.entity.projectile.ThrownEgg",
        K::Fireball => "net.minecraft.world.entity.projectile.Fireball",
        K::FishingHook => "net.minecraft.world.entity.projectile.FishingHook",
        K::PrimedTnt => "net.minecraft.world.entity.item.PrimedTnt",
        K::FallingBlock => "net.minecraft.world.entity.item.FallingTile",
        K::Minecart => "net.minecraft.world.entity.item.Minecart",
        K::Boat => "net.minecraft.world.entity.item.Boat",
        K::Lightning => "net.minecraft.world.entity.Lightning",
        K::Mob => "net.minecraft.world.entity.Mob",
        K::Monster => "net.minecraft.world.entity.monster.Monster",
        K::Creeper => "net.minecraft.world.entity.monster.Creeper",
        K::Skeleton => "net.minecraft.world.entity.monster.Skeleton",
        K::Spider => "net.minecraft.world.entity.monster.Spider",
        K::Giant => "net.minecraft.world.entity.monster.Giant",
        K::Zombie => "net.minecraft.world.entity.monster.Zombie",
        K::PigZombie => "net.minecraft.world.entity.monster.PigZombie",
        K::Slime => "net.minecraft.world.entity.monster.Slime",
        K::Ghast => "net.minecraft.world.entity.monster.Ghast",
        K::Pig => "net.minecraft.world.entity.animal.Pig",
        K::Sheep => "net.minecraft.world.entity.animal.Sheep",
        K::Cow => "net.minecraft.world.entity.animal.Cow",
        K::Chicken => "net.minecraft.world.entity.animal.Chicken",
        K::Wolf => "net.minecraft.world.entity.animal.Wolf",
        K::Squid => "net.minecraft.world.entity.animal.Squid",
        K::Player if local => "net.minecraft.client.player.LocalPlayer",
        K::Player => "net.minecraft.client.player.RemotePlayer",
        K::Other => "net.minecraft.world.entity.Entity",
    }
}

/// `typeName(e)`: "LocalPlayer" for the player the harness drives, the save id of a saved type, else the class's
/// simple name.
pub fn type_name(kind: pc_world::entity::EntityKind, local: bool) -> &'static str {
    if kind == pc_world::entity::EntityKind::Player && local {
        return "LocalPlayer";
    }
    if let Some(id) = pc_world::entity::entity_io::get_encode_id(kind) {
        return id;
    }
    let class = entity_class(kind, local);
    &class[class.rfind('.').map_or(0, |i| i + 1)..]
}

/// Other names for entity types.
const ENTITY_ALIASES: &[(&str, &str)] = &[
    ("tnt", "PrimedTnt"),
    ("fallingblock", "FallingSand"),
    ("zombiepigman", "PigZombie"),
    ("itementity", "Item"),
    ("droppeditem", "Item"),
    ("lightningbolt", "Lightning"),
    ("thrownegg", "Egg"),
    ("human", "Player"),
    ("npc", "Player"),
];

/// Java's `String.CASE_INSENSITIVE_ORDER`.
fn case_insensitive(a: &&str, b: &&str) -> std::cmp::Ordering {
    let lower = |s: &str| s.chars().flat_map(|c| c.to_uppercase()).flat_map(|c| c.to_lowercase()).collect::<String>();
    lower(a).cmp(&lower(b))
}

/// Every entity type the harness can spawn, sorted.
pub fn entity_types() -> Vec<&'static str> {
    use pc_world::entity::entity_io;
    let mut types: Vec<&'static str> =
        entity_io::TYPES.iter().filter(|t| entity_io::can_make(t.0)).map(|t| t.1).collect();
    types.extend(["Player", "Lightning", "Fireball", "Egg", "FishingHook"]);
    types.sort_by(case_insensitive);
    types
}

/// The living mob types, for galleries.
pub fn mob_types() -> Vec<&'static str> {
    use pc_world::entity::entity_io;
    let mut mobs: Vec<&'static str> =
        entity_io::TYPES.iter().filter(|t| entity_io::can_make(t.0) && t.0.is_mob()).map(|t| t.1).collect();
    mobs.sort_by(case_insensitive);
    mobs.push("Player");
    mobs
}

/// The type a name means: an alias, or a type's own name in any case.
pub fn resolve_entity_type(name: &str) -> HResult<&'static str> {
    let k = key(name);
    if let Some((_, t)) = ENTITY_ALIASES.iter().find(|(a, _)| *a == k) {
        return Ok(t);
    }
    entity_types()
        .into_iter()
        .find(|t| key(t) == k)
        .ok_or_else(|| HarnessException(format!("Unknown entity type '{name}'; 'list entities' shows them")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_by_key_english_and_texture_name() {
        assert_eq!(key("Gold Ore"), "goldore");
        assert_eq!(block_id("blockGold").unwrap(), 41);
        assert_eq!(block_id("oreGold").unwrap(), 14);
        assert_eq!(block_id("Gold Ore").unwrap(), 14);
        assert_eq!(block_id("air").unwrap(), 0);
        assert_eq!(block_id("1").unwrap(), 1);
        assert_eq!(parse_block("cloth:14").unwrap(), (35, 14));
        assert_eq!(block_id("nonsense").unwrap_err().0, "Unknown block 'nonsense'; 'list blocks' shows them");
        assert_eq!(block_id("300").unwrap_err().0, "Unknown block '300'; 'list blocks' shows them");
        assert_eq!(parse_block("stone:x").unwrap_err().0, "Bad data value in 'stone:x'");
        assert_eq!(block_name(41), "blockGold");
    }

    #[test]
    fn items_before_blocks() {
        let stack = parse_item("pickaxeDiamond", 1).unwrap();
        assert_eq!(stack.id, 278);
        assert_eq!(item_name(Some(&stack)), "pickaxeDiamond x1 (id 278)");
        assert_eq!(parse_item("stone", 64).unwrap().id, 1);
        assert_eq!(item_type_name(&parse_item("dyePowder:4", 1).unwrap()), "dyePowder.blue:4");
        assert_eq!(parse_item("0", 1).unwrap_err().0, "No item with id 0");
        assert_eq!(item_name(None), "empty");
    }

    #[test]
    fn entity_types_sorted_with_the_extras() {
        let types = entity_types();
        assert!(!types.contains(&"Mob"));
        assert_eq!(&types[..4], ["Arrow", "Boat", "Chicken", "Cow"]);
        assert!(types.contains(&"FishingHook") && types.contains(&"Monster"));
        assert_eq!(mob_types().last(), Some(&"Player"));
        assert_eq!(resolve_entity_type("zombie_pigman").unwrap(), "PigZombie");
        assert_eq!(resolve_entity_type("pig").unwrap(), "Pig");
        assert!(resolve_entity_type("dragon").is_err());
    }
}
