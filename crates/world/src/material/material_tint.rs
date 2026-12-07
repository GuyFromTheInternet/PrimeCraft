//! `world.level.material.MaterialTint`: the colour a material shows on a map.

/// A map colour: its index in [`TINTS`] and its RGB.
#[derive(Debug, PartialEq, Eq)]
pub struct MaterialTint {
    pub id: i32,
    pub rgb: i32,
}

pub static AIR: MaterialTint = MaterialTint { id: 0, rgb: 0 };
pub static GRASS: MaterialTint = MaterialTint { id: 1, rgb: 8368696 };
pub static SAND: MaterialTint = MaterialTint { id: 2, rgb: 16247203 };
pub static CLOTH: MaterialTint = MaterialTint { id: 3, rgb: 10987431 };
pub static LAVA: MaterialTint = MaterialTint { id: 4, rgb: 16711680 };
pub static ICE: MaterialTint = MaterialTint { id: 5, rgb: 10526975 };
pub static METAL: MaterialTint = MaterialTint { id: 6, rgb: 10987431 };
pub static PLANT: MaterialTint = MaterialTint { id: 7, rgb: 31744 };
pub static SNOW: MaterialTint = MaterialTint { id: 8, rgb: 16777215 };
pub static CLAY: MaterialTint = MaterialTint { id: 9, rgb: 10791096 };
pub static DIRT: MaterialTint = MaterialTint { id: 10, rgb: 12020271 };
pub static STONE: MaterialTint = MaterialTint { id: 11, rgb: 7368816 };
pub static WATER: MaterialTint = MaterialTint { id: 12, rgb: 4210943 };
pub static WOOD: MaterialTint = MaterialTint { id: 13, rgb: 6837042 };

/// `MaterialTint.tints`: indexed by id; 14 and 15 are empty.
pub static TINTS: [Option<&MaterialTint>; 16] = [
    Some(&AIR),
    Some(&GRASS),
    Some(&SAND),
    Some(&CLOTH),
    Some(&LAVA),
    Some(&ICE),
    Some(&METAL),
    Some(&PLANT),
    Some(&SNOW),
    Some(&CLAY),
    Some(&DIRT),
    Some(&STONE),
    Some(&WATER),
    Some(&WOOD),
    None,
    None,
];
