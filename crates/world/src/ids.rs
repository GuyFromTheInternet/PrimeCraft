//! Block ids, named as the Java fields in `Tile` are (so `Tile.rock.id` ports as `ids::block::ROCK`), with what the
//! block is today in each line's comment. 97-101 are PrimeCraft's Konsent blocks.
//!
//! Ids are `i32`, as Java's are: `Level.getTile` returns an int and gameplay code does arithmetic and comparisons on
//! them. Storage keeps them in bytes (chunks) or `u16` (wherever more than 256 ever matter); the API does not.
//!
//! Item ids (`Item.items`, 256 and up) are in [`item`], named after the fields of `Item`.

/// Block ids. 0 is air: no block, not a block.
pub mod block {
    pub const AIR: i32 = 0;
    /// Stone.
    pub const ROCK: i32 = 1;
    pub const GRASS: i32 = 2;
    pub const DIRT: i32 = 3;
    /// Cobblestone.
    pub const STONE_BRICK: i32 = 4;
    /// Planks.
    pub const WOOD: i32 = 5;
    pub const SAPLING: i32 = 6;
    /// Bedrock.
    pub const UNBREAKABLE: i32 = 7;
    /// Flowing water.
    pub const WATER: i32 = 8;
    /// Still water.
    pub const CALM_WATER: i32 = 9;
    /// Flowing lava.
    pub const LAVA: i32 = 10;
    /// Still lava.
    pub const CALM_LAVA: i32 = 11;
    pub const SAND: i32 = 12;
    pub const GRAVEL: i32 = 13;
    pub const GOLD_ORE: i32 = 14;
    pub const IRON_ORE: i32 = 15;
    pub const COAL_ORE: i32 = 16;
    /// Log.
    pub const TREE_TRUNK: i32 = 17;
    pub const LEAVES: i32 = 18;
    pub const SPONGE: i32 = 19;
    pub const GLASS: i32 = 20;
    pub const LAPIS_ORE: i32 = 21;
    pub const LAPIS_BLOCK: i32 = 22;
    pub const DISPENSER: i32 = 23;
    pub const SAND_STONE: i32 = 24;
    /// Note block.
    pub const MUSIC_BLOCK: i32 = 25;
    pub const BED: i32 = 26;
    /// Powered rail.
    pub const GOLDEN_RAIL: i32 = 27;
    pub const DETECTOR_RAIL: i32 = 28;
    /// Sticky piston.
    pub const PISTON_STICKY_BASE: i32 = 29;
    /// Cobweb.
    pub const WEB: i32 = 30;
    pub const TALLGRASS: i32 = 31;
    pub const DEAD_BUSH: i32 = 32;
    /// Piston.
    pub const PISTON_BASE: i32 = 33;
    /// Piston head.
    pub const PISTON_ARM: i32 = 34;
    /// Wool.
    pub const CLOTH: i32 = 35;
    /// A block being moved by a piston.
    pub const PISTON_PIECE: i32 = 36;
    /// Dandelion.
    pub const FLOWER: i32 = 37;
    pub const ROSE: i32 = 38;
    /// Brown mushroom.
    pub const MUSHROOM1: i32 = 39;
    /// Red mushroom.
    pub const MUSHROOM2: i32 = 40;
    pub const GOLD_BLOCK: i32 = 41;
    pub const IRON_BLOCK: i32 = 42;
    /// Double slab.
    pub const STONE_SLAB: i32 = 43;
    /// Slab.
    pub const STONE_SLAB_HALF: i32 = 44;
    /// Bricks.
    pub const RED_BRICK: i32 = 45;
    pub const TNT: i32 = 46;
    pub const BOOKSHELF: i32 = 47;
    /// Mossy cobblestone.
    pub const MOSS_STONE: i32 = 48;
    pub const OBSIDIAN: i32 = 49;
    pub const TORCH: i32 = 50;
    pub const FIRE: i32 = 51;
    pub const MOB_SPAWNER: i32 = 52;
    /// Wooden stairs.
    pub const STAIRS_WOOD: i32 = 53;
    pub const CHEST: i32 = 54;
    /// Redstone wire.
    pub const RED_STONE_DUST: i32 = 55;
    /// Diamond ore (MCP named it emerald before emeralds existed).
    pub const EMERALD_ORE: i32 = 56;
    /// Diamond block.
    pub const EMERALD_BLOCK: i32 = 57;
    /// Crafting table.
    pub const WORK_BENCH: i32 = 58;
    /// Wheat.
    pub const CROPS: i32 = 59;
    pub const FARMLAND: i32 = 60;
    pub const FURNACE: i32 = 61;
    pub const FURNACE_LIT: i32 = 62;
    /// Standing sign.
    pub const SIGN: i32 = 63;
    pub const DOOR_WOOD: i32 = 64;
    pub const LADDER: i32 = 65;
    pub const RAIL: i32 = 66;
    /// Cobblestone stairs.
    pub const STAIRS_STONE: i32 = 67;
    pub const WALL_SIGN: i32 = 68;
    pub const LEVER: i32 = 69;
    pub const PRESSURE_PLATE_STONE: i32 = 70;
    pub const DOOR_IRON: i32 = 71;
    pub const PRESSURE_PLATE_WOOD: i32 = 72;
    pub const RED_STONE_ORE: i32 = 73;
    pub const RED_STONE_ORE_LIT: i32 = 74;
    /// Redstone torch, off.
    pub const NOT_GATE_OFF: i32 = 75;
    /// Redstone torch, on.
    pub const NOT_GATE_ON: i32 = 76;
    pub const BUTTON: i32 = 77;
    /// Snow layer.
    pub const TOP_SNOW: i32 = 78;
    pub const ICE: i32 = 79;
    /// Snow block.
    pub const SNOW: i32 = 80;
    pub const CACTUS: i32 = 81;
    pub const CLAY: i32 = 82;
    /// Sugar cane.
    pub const REEDS: i32 = 83;
    /// Jukebox.
    pub const RECORD_PLAYER: i32 = 84;
    pub const FENCE: i32 = 85;
    pub const PUMPKIN: i32 = 86;
    /// Netherrack.
    pub const HELL_ROCK: i32 = 87;
    /// Soul sand.
    pub const HELL_SAND: i32 = 88;
    /// Glowstone.
    pub const LIGHT_GEM: i32 = 89;
    /// Nether portal.
    pub const PORTAL_TILE: i32 = 90;
    /// Jack o'lantern.
    pub const LIT_PUMPKIN: i32 = 91;
    pub const CAKE: i32 = 92;
    /// Repeater, off.
    pub const DIODE_OFF: i32 = 93;
    /// Repeater, on.
    pub const DIODE_ON: i32 = 94;
    /// The April Fools' locked chest.
    pub const LOCKED_CHEST: i32 = 95;
    pub const TRAPDOOR: i32 = 96;
    /// PrimeCraft (Konsent): cream brick; data 1 adds the red band.
    pub const CREAM_BRICK: i32 = 97;
    /// PrimeCraft (Konsent): scaffold tube.
    pub const SCAFFOLD: i32 = 98;
    /// PrimeCraft (Konsent): construction netting.
    pub const NETTING: i32 = 99;
    /// PrimeCraft (Konsent): PVC window.
    pub const WINDOW: i32 = 100;
    /// PrimeCraft (Konsent): scaffold boards.
    pub const DECK: i32 = 101;

    /// One past the highest block id in use.
    pub const COUNT: i32 = 102;
}

/// Item ids (`Item.items`, 256 and up), named as the Java fields in `Item` are (so `Item.pickAxe_iron.id` ports as
/// `ids::item::PICK_AXE_IRON`). Block items have their block's id and are not listed: `Item.items[id]` for a block id
/// below 256 is its `TileItem`.
pub mod item {
    pub const SHOVEL_IRON: i32 = 256;
    pub const PICK_AXE_IRON: i32 = 257;
    pub const HATCHET_IRON: i32 = 258;
    pub const FLINT_AND_STEEL: i32 = 259;
    pub const APPLE: i32 = 260;
    pub const BOW: i32 = 261;
    pub const ARROW: i32 = 262;
    pub const COAL: i32 = 263;
    pub const EMERALD: i32 = 264;
    pub const IRON_INGOT: i32 = 265;
    pub const GOLD_INGOT: i32 = 266;
    pub const SWORD_IRON: i32 = 267;
    pub const SWORD_WOOD: i32 = 268;
    pub const SHOVEL_WOOD: i32 = 269;
    pub const PICK_AXE_WOOD: i32 = 270;
    pub const HATCHET_WOOD: i32 = 271;
    pub const SWORD_STONE: i32 = 272;
    pub const SHOVEL_STONE: i32 = 273;
    pub const PICK_AXE_STONE: i32 = 274;
    pub const HATCHET_STONE: i32 = 275;
    pub const SWORD_EMERALD: i32 = 276;
    pub const SHOVEL_EMERALD: i32 = 277;
    pub const PICK_AXE_EMERALD: i32 = 278;
    pub const HATCHET_EMERALD: i32 = 279;
    pub const STICK: i32 = 280;
    pub const BOWL: i32 = 281;
    pub const MUSHROOM_STEW: i32 = 282;
    pub const SWORD_GOLD: i32 = 283;
    pub const SHOVEL_GOLD: i32 = 284;
    pub const PICK_AXE_GOLD: i32 = 285;
    pub const HATCHET_GOLD: i32 = 286;
    pub const STRING: i32 = 287;
    pub const FEATHER: i32 = 288;
    pub const SULPHUR: i32 = 289;
    pub const HOE_WOOD: i32 = 290;
    pub const HOE_STONE: i32 = 291;
    pub const HOE_IRON: i32 = 292;
    pub const HOE_EMERALD: i32 = 293;
    pub const HOE_GOLD: i32 = 294;
    pub const SEEDS: i32 = 295;
    pub const WHEAT: i32 = 296;
    pub const BREAD: i32 = 297;
    pub const HELMET_CLOTH: i32 = 298;
    pub const CHESTPLATE_CLOTH: i32 = 299;
    pub const LEGGINGS_CLOTH: i32 = 300;
    pub const BOOTS_CLOTH: i32 = 301;
    pub const HELMET_CHAIN: i32 = 302;
    pub const CHESTPLATE_CHAIN: i32 = 303;
    pub const LEGGINGS_CHAIN: i32 = 304;
    pub const BOOTS_CHAIN: i32 = 305;
    pub const HELMET_IRON: i32 = 306;
    pub const CHESTPLATE_IRON: i32 = 307;
    pub const LEGGINGS_IRON: i32 = 308;
    pub const BOOTS_IRON: i32 = 309;
    pub const HELMET_DIAMOND: i32 = 310;
    pub const CHESTPLATE_DIAMOND: i32 = 311;
    pub const LEGGINGS_DIAMOND: i32 = 312;
    pub const BOOTS_DIAMOND: i32 = 313;
    pub const HELMET_GOLD: i32 = 314;
    pub const CHESTPLATE_GOLD: i32 = 315;
    pub const LEGGINGS_GOLD: i32 = 316;
    pub const BOOTS_GOLD: i32 = 317;
    pub const FLINT: i32 = 318;
    pub const PORK_CHOP_RAW: i32 = 319;
    pub const PORK_CHOP_COOKED: i32 = 320;
    pub const PAINTING: i32 = 321;
    pub const APPLE_GOLD: i32 = 322;
    pub const SIGN: i32 = 323;
    pub const DOOR_WOOD: i32 = 324;
    pub const BUCKET_EMPTY: i32 = 325;
    pub const BUCKET_WATER: i32 = 326;
    pub const BUCKET_LAVA: i32 = 327;
    pub const MINECART: i32 = 328;
    pub const SADDLE: i32 = 329;
    pub const DOOR_IRON: i32 = 330;
    pub const RED_STONE: i32 = 331;
    pub const SNOW_BALL: i32 = 332;
    pub const BOAT: i32 = 333;
    pub const LEATHER: i32 = 334;
    pub const MILK: i32 = 335;
    pub const BRICK: i32 = 336;
    pub const CLAY: i32 = 337;
    pub const REEDS: i32 = 338;
    pub const PAPER: i32 = 339;
    pub const BOOK: i32 = 340;
    pub const SLIME_BALL: i32 = 341;
    pub const MINECART_CHEST: i32 = 342;
    pub const MINECART_FURNACE: i32 = 343;
    pub const EGG: i32 = 344;
    pub const COMPASS: i32 = 345;
    pub const FISHING_ROD: i32 = 346;
    pub const CLOCK: i32 = 347;
    pub const YELLOW_DUST: i32 = 348;
    pub const FISH_RAW: i32 = 349;
    pub const FISH_COOKED: i32 = 350;
    pub const DYE_POWDER: i32 = 351;
    pub const BONE: i32 = 352;
    pub const SUGAR: i32 = 353;
    pub const CAKE: i32 = 354;
    pub const BED: i32 = 355;
    pub const DIODE: i32 = 356;
    pub const COOKIE: i32 = 357;
    pub const MAP: i32 = 358;
    pub const SHEARS: i32 = 359;
    pub const RECORD_01: i32 = 2256;
    pub const RECORD_02: i32 = 2257;
}

#[cfg(test)]
mod tests {
    use super::block;

    #[test]
    fn ids_are_the_java_ones() {
        // Spot checks against Tile.java; WP02's registry test checks every id against a JVM dump.
        assert_eq!(block::ROCK, 1);
        assert_eq!(block::CLOTH, 35);
        assert_eq!(block::PRESSURE_PLATE_STONE, 70);
        assert_eq!(block::BUTTON, 77);
        assert_eq!(block::TRAPDOOR, 96);
        assert_eq!(block::DECK, block::COUNT - 1);
    }
}
