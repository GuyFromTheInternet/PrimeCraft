//! Biomes and the biome source (Java: `net.minecraft.world.level.biome`), bit-exact to b1.7.3.
//!
//! - [`Biome`]: the thirteen biomes as data. Java's subclasses (`ForestBiome`, `TaigaBiome` and the rest) only added
//!   mobs and overrode the choice of tree or the sky colour, so they are folded in here: their mobs are in each
//!   biome's lists, and their overrides are the arms of a `match` on [`BiomeId`].
//! - [`BiomeSource`]: temperature, downfall and biome for any column, from the seed. [`FixedBiomeSource`] is the
//!   one-biome source of the Nether, the sky dimension and flat worlds.
//!
//! Mob lists name entities by their save id (`"Zombie"`), which [`crate::entity::entity_io::new_entity`] makes into
//! an entity. `Biome::get_mobs` picks a list by [`crate::entity::MobCategory`].
//!
//! Work package WP03 (docs/WORK_PACKAGES.md).

pub mod biome_source;
pub mod fixed_biome_source;

pub use biome_source::{BiomeBlock, BiomeSample, BiomeSource};
pub use fixed_biome_source::FixedBiomeSource;

use crate::ids::block;
use pc_core::JavaRandom;
use pc_core::java::hsb_to_rgb;

/// Which biome, in the order b1.7.3 creates them. b1.7.3 has no biome ids of its own; this one is for matching and
/// for indexing [`Biome::ALL`]. It is never saved.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum BiomeId {
    RainForest,
    Swampland,
    SeasonalForest,
    Forest,
    Savanna,
    Shrubland,
    Taiga,
    Desert,
    Plains,
    IceDesert,
    Tundra,
    Hell,
    Sky,
}

/// `Biome.MobSpawnerData`: one kind of mob a biome spawns, and its weight in the draw.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct MobSpawnerData {
    /// The entity's save id (`EntityIO`'s name for it), where Java held the class.
    pub entity_id: &'static str,
    pub random_weight: i32,
}

const fn mob(entity_id: &'static str, random_weight: i32) -> MobSpawnerData {
    MobSpawnerData { entity_id, random_weight }
}

/// `Biome()`'s monsters.
const ENEMIES: &[MobSpawnerData] =
    &[mob("Spider", 10), mob("Zombie", 10), mob("Skeleton", 10), mob("Creeper", 10), mob("Slime", 10)];
/// `Biome()`'s animals.
const FRIENDLIES: &[MobSpawnerData] = &[mob("Sheep", 12), mob("Pig", 10), mob("Chicken", 10), mob("Cow", 8)];
/// `ForestBiome()` and `TaigaBiome()` add wolves to `Biome()`'s animals.
const FRIENDLIES_WITH_WOLVES: &[MobSpawnerData] =
    &[mob("Sheep", 12), mob("Pig", 10), mob("Chicken", 10), mob("Cow", 8), mob("Wolf", 2)];
/// `Biome()`'s water animals.
const WATER_FRIENDLIES: &[MobSpawnerData] = &[mob("Squid", 10)];
/// `HellBiome()` clears the lists and spawns these.
const HELL_ENEMIES: &[MobSpawnerData] = &[mob("Ghast", 10), mob("PigZombie", 10)];
/// `SkyBiome()` clears the lists and spawns these.
const SKY_FRIENDLIES: &[MobSpawnerData] = &[mob("Chicken", 10)];

/// Which tree feature a biome chose (`Biome.getTreeFeature`). The features themselves are WP09's.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum TreeKind {
    /// `BasicTree`: the big oak.
    BasicTree,
    /// `TreeFeature`: the small oak.
    Tree,
    /// `BirchFeature`.
    Birch,
    /// `PineFeature`.
    Pine,
    /// `SpruceFeature`.
    Spruce,
}

/// `Biome`: what a biome is. Every biome is a static, made once; compare them with `==` (by id) or by
/// [`Biome::id`].
#[derive(Debug)]
pub struct Biome {
    pub id: BiomeId,
    pub name: &'static str,
    /// The colour on b1.7.3's (unused) biome map.
    pub color: i32,
    /// The block on top of the surface: grass, or sand in deserts.
    pub top_material: u8,
    /// The blocks under the top: dirt, or sand in deserts.
    pub material: u8,
    pub leaf_color: i32,
    enemies: &'static [MobSpawnerData],
    friendlies: &'static [MobSpawnerData],
    water_friendlies: &'static [MobSpawnerData],
    snow_covered: bool,
    rain_allowed: bool,
}

impl PartialEq for Biome {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for Biome {}

/// The defaults of `Biome`'s field initialisers and constructor.
const BASE: Biome = Biome {
    id: BiomeId::Plains,
    name: "",
    color: 0,
    top_material: block::GRASS as u8,
    material: block::DIRT as u8,
    leaf_color: 5169201,
    enemies: ENEMIES,
    friendlies: FRIENDLIES,
    water_friendlies: WATER_FRIENDLIES,
    snow_covered: false,
    rain_allowed: true,
};

/// `Biome.rainForest`.
pub static RAIN_FOREST: Biome =
    Biome { id: BiomeId::RainForest, name: "Rainforest", color: 588342, leaf_color: 2094168, ..BASE };
/// `Biome.swampland`.
pub static SWAMPLAND: Biome =
    Biome { id: BiomeId::Swampland, name: "Swampland", color: 522674, leaf_color: 9154376, ..BASE };
/// `Biome.seasonalForest`.
pub static SEASONAL_FOREST: Biome =
    Biome { id: BiomeId::SeasonalForest, name: "Seasonal Forest", color: 10215459, ..BASE };
/// `Biome.forest`.
pub static FOREST: Biome = Biome {
    id: BiomeId::Forest,
    name: "Forest",
    color: 353825,
    leaf_color: 5159473,
    friendlies: FRIENDLIES_WITH_WOLVES,
    ..BASE
};
/// `Biome.savanna`.
pub static SAVANNA: Biome = Biome { id: BiomeId::Savanna, name: "Savanna", color: 14278691, ..BASE };
/// `Biome.shrubland`.
pub static SHRUBLAND: Biome = Biome { id: BiomeId::Shrubland, name: "Shrubland", color: 10595616, ..BASE };
/// `Biome.taiga`.
pub static TAIGA: Biome = Biome {
    id: BiomeId::Taiga,
    name: "Taiga",
    color: 3060051,
    leaf_color: 8107825,
    friendlies: FRIENDLIES_WITH_WOLVES,
    snow_covered: true,
    ..BASE
};
/// `Biome.desert`. `Biome.recalc` gives it sand for both top and filler.
pub static DESERT: Biome = Biome {
    id: BiomeId::Desert,
    name: "Desert",
    color: 16421912,
    top_material: block::SAND as u8,
    material: block::SAND as u8,
    rain_allowed: false,
    ..BASE
};
/// `Biome.plains`.
pub static PLAINS: Biome = Biome { id: BiomeId::Plains, name: "Plains", color: 16767248, ..BASE };
/// `Biome.iceDesert`. `Biome.recalc` gives it sand for both top and filler.
pub static ICE_DESERT: Biome = Biome {
    id: BiomeId::IceDesert,
    name: "Ice Desert",
    color: 16772499,
    top_material: block::SAND as u8,
    material: block::SAND as u8,
    leaf_color: 12899129,
    snow_covered: true,
    rain_allowed: false,
    ..BASE
};
/// `Biome.tundra`.
pub static TUNDRA: Biome =
    Biome { id: BiomeId::Tundra, name: "Tundra", color: 5762041, leaf_color: 12899129, snow_covered: true, ..BASE };
/// `Biome.hell`.
pub static HELL: Biome = Biome {
    id: BiomeId::Hell,
    name: "Hell",
    color: 16711680,
    enemies: HELL_ENEMIES,
    friendlies: &[],
    water_friendlies: &[],
    rain_allowed: false,
    ..BASE
};
/// `Biome.sky`.
pub static SKY: Biome = Biome {
    id: BiomeId::Sky,
    name: "Sky",
    color: 8421631,
    enemies: &[],
    friendlies: SKY_FRIENDLIES,
    water_friendlies: &[],
    rain_allowed: false,
    ..BASE
};

/// `_getBiome` for every cell of the 64 × 64 climate table, as `Biome.recalc` fills `Biome.map`. Computed at compile
/// time; float arithmetic in `const fn` is IEEE, as at run time.
static MAP: [BiomeId; 4096] = {
    let mut map = [BiomeId::Plains; 4096];
    let mut a = 0;
    while a < 64 {
        let mut b = 0;
        while b < 64 {
            map[a + b * 64] = Biome::_get_biome(a as f32 / 63.0, b as f32 / 63.0);
            b += 1;
        }
        a += 1;
    }
    map
};

impl Biome {
    /// Every biome, in b1.7.3's order of creation; `ALL[id as usize]` is the biome with that id.
    pub const ALL: [&'static Biome; 13] = [
        &RAIN_FOREST,
        &SWAMPLAND,
        &SEASONAL_FOREST,
        &FOREST,
        &SAVANNA,
        &SHRUBLAND,
        &TAIGA,
        &DESERT,
        &PLAINS,
        &ICE_DESERT,
        &TUNDRA,
        &HELL,
        &SKY,
    ];

    /// The biome with this id.
    #[inline]
    pub fn by_id(id: BiomeId) -> &'static Biome {
        Self::ALL[id as usize]
    }

    /// `Biome.getBiome(temperature, downfall)`: the biome for a climate, looked up in the 64 × 64 table.
    #[inline]
    pub fn get_biome(temperature: f64, downfall: f64) -> &'static Biome {
        let a = (temperature * 63.0) as i32;
        let b = (downfall * 63.0) as i32;
        Self::by_id(MAP[(a + b * 64) as usize])
    }

    /// `Biome._getBiome(temperature, downfall)`: the rule the table is made from.
    pub const fn _get_biome(temperature: f32, downfall: f32) -> BiomeId {
        let downfall = downfall * temperature;
        if temperature < 0.1 {
            return BiomeId::Tundra;
        }
        if downfall < 0.2 {
            if temperature < 0.5 {
                BiomeId::Tundra
            } else if temperature < 0.95 {
                BiomeId::Savanna
            } else {
                BiomeId::Desert
            }
        } else if downfall > 0.5 && temperature < 0.7 {
            BiomeId::Swampland
        } else if temperature < 0.5 {
            BiomeId::Taiga
        } else if temperature < 0.97 {
            if downfall < 0.35 { BiomeId::Shrubland } else { BiomeId::Forest }
        } else if downfall < 0.45 {
            BiomeId::Plains
        } else if downfall < 0.9 {
            BiomeId::SeasonalForest
        } else {
            BiomeId::RainForest
        }
    }

    /// `getTreeFeature(random)`: which tree to plant, drawing from `random` as each biome class does.
    pub fn get_tree_feature(&self, random: &mut JavaRandom) -> TreeKind {
        match self.id {
            // ForestBiome
            BiomeId::Forest => {
                if random.next_int_bounded(5) == 0 {
                    TreeKind::Birch
                } else if random.next_int_bounded(3) == 0 {
                    TreeKind::BasicTree
                } else {
                    TreeKind::Tree
                }
            }
            // RainforestBiome
            BiomeId::RainForest => {
                if random.next_int_bounded(3) == 0 {
                    TreeKind::BasicTree
                } else {
                    TreeKind::Tree
                }
            }
            // TaigaBiome
            BiomeId::Taiga => {
                if random.next_int_bounded(3) == 0 {
                    TreeKind::Pine
                } else {
                    TreeKind::Spruce
                }
            }
            _ => {
                if random.next_int_bounded(10) == 0 {
                    TreeKind::BasicTree
                } else {
                    TreeKind::Tree
                }
            }
        }
    }

    /// `getSkyColor(temp)`: the sky's colour (0xAARRGGBB) for a temperature from
    /// [`BiomeSource::get_temperature`]. The sky biome's is fixed.
    pub fn get_sky_color(&self, temp: f32) -> i32 {
        if self.id == BiomeId::Sky {
            return 12632319;
        }
        let mut temp = temp / 3.0;
        if temp < -1.0 {
            temp = -1.0;
        }
        if temp > 1.0 {
            temp = 1.0;
        }
        hsb_to_rgb(0.62222224 - temp * 0.05, 0.5 + temp * 0.1, 1.0)
    }

    /// The monsters it spawns (`getMobs(MobCategory.monster)`).
    pub fn enemies(&self) -> &'static [MobSpawnerData] {
        self.enemies
    }

    /// The animals it spawns (`getMobs(MobCategory.creature)`).
    pub fn friendlies(&self) -> &'static [MobSpawnerData] {
        self.friendlies
    }

    /// The water animals it spawns (`getMobs(MobCategory.waterCreature)`).
    pub fn water_friendlies(&self) -> &'static [MobSpawnerData] {
        self.water_friendlies
    }

    /// `isSnowCovered()`.
    pub fn is_snow_covered(&self) -> bool {
        self.snow_covered
    }

    /// `canRain()`: never where it snows instead.
    pub fn can_rain(&self) -> bool {
        if self.snow_covered { false } else { self.rain_allowed }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_index_all() {
        for (i, b) in Biome::ALL.iter().enumerate() {
            assert_eq!(b.id as usize, i, "{}", b.name);
        }
    }

    #[test]
    fn tree_choices_draw_like_java() {
        // Forest: nextInt(5) == 0 is birch; the next draw is nextInt(3) only when it is not.
        let mut r = JavaRandom::new(1);
        let mut expect = JavaRandom::new(1);
        let kind = FOREST.get_tree_feature(&mut r);
        let first = expect.next_int_bounded(5);
        let want = if first == 0 {
            TreeKind::Birch
        } else if expect.next_int_bounded(3) == 0 {
            TreeKind::BasicTree
        } else {
            TreeKind::Tree
        };
        assert_eq!(kind, want);
        assert_eq!(r.next_int(), expect.next_int());
    }

    #[test]
    fn rain_and_snow() {
        assert!(!TAIGA.can_rain());
        assert!(!DESERT.can_rain());
        assert!(PLAINS.can_rain());
        assert!(TUNDRA.is_snow_covered());
        assert_eq!(SKY.get_sky_color(0.5), 12632319);
    }
}
