//! Block ids, named as the Java fields in `Tile` are (so `Tile.rock.id` ports as `ids::block::ROCK`), with what the
//! block is today in each line's comment. 97-101 are PrimeCraft's Konsent blocks.
//!
//! Ids are `i32`, as Java's are: `Level.getTile` returns an int and gameplay code does arithmetic and comparisons on
//! them. Storage keeps them in bytes (chunks) or `u16` (wherever more than 256 ever matter); the API does not.
//!
//! Item ids (`Item.items`, 256 and up) join this file with the item registry (WP02).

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
