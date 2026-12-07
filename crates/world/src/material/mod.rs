//! `world.level.material.Material`: what a block is made of, and the flags the game reads from it.
//!
//! Java made one subclass per kind (gas, liquid, decoration, portal) that overrode four flags. Here a material is
//! plain data: the four flags are fields, set by the constructor of each kind ([`gas`], [`liquid`], [`decoration`],
//! [`portal`]), and the builder flags (`flammable`, `neverBuildable` and the rest) are fields too.
//!
//! The materials are statics, as in Java. Java compared them by identity (`material == Material.water`); here they
//! compare by [`Material::id`], their place in Java's static order, so `*m == WATER` and `std::ptr::eq` agree.

pub mod decoration;
pub mod gas;
pub mod liquid;
pub mod material_tint;
pub mod portal;

pub use material_tint::MaterialTint;

/// A material. Every field is fixed at start-up; see the module docs.
#[derive(Debug)]
pub struct Material {
    /// The place in Java's static order, 0 (air) to 27 (piston). Identity, for `==`.
    pub id: u8,
    /// The Java field name, for debugging and dumps.
    pub name: &'static str,
    pub tint: &'static MaterialTint,
    is_liquid: bool,
    is_solid: bool,
    blocks_light: bool,
    blocks_motion: bool,
    flammable: bool,
    replaceable: bool,
    never_buildable: bool,
    is_always_destroyable: bool,
    piston_reaction: i32,
}

impl PartialEq for Material {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for Material {}

impl Material {
    /// `new Material(tint)`: a plain solid material.
    pub(crate) const fn new(id: u8, name: &'static str, tint: &'static MaterialTint) -> Self {
        Material {
            id,
            name,
            tint,
            is_liquid: false,
            is_solid: true,
            blocks_light: true,
            blocks_motion: true,
            flammable: false,
            replaceable: false,
            never_buildable: false,
            is_always_destroyable: true,
            piston_reaction: 0,
        }
    }

    const fn never_buildable(mut self) -> Self {
        self.never_buildable = true;
        self
    }

    const fn not_always_destroyable(mut self) -> Self {
        self.is_always_destroyable = false;
        self
    }

    const fn flammable(mut self) -> Self {
        self.flammable = true;
        self
    }

    pub(crate) const fn replaceable(mut self) -> Self {
        self.replaceable = true;
        self
    }

    pub(crate) const fn set_broken_by_piston(mut self) -> Self {
        self.piston_reaction = 1;
        self
    }

    const fn set_blocks_piston(mut self) -> Self {
        self.piston_reaction = 2;
        self
    }

    pub const fn is_liquid(&self) -> bool {
        self.is_liquid
    }

    pub const fn is_solid(&self) -> bool {
        self.is_solid
    }

    pub const fn blocks_light(&self) -> bool {
        self.blocks_light
    }

    pub const fn blocks_motion(&self) -> bool {
        self.blocks_motion
    }

    pub const fn is_flammable(&self) -> bool {
        self.flammable
    }

    pub const fn is_replaceable(&self) -> bool {
        self.replaceable
    }

    /// Whether things may be built against it: never for glass, ice, leaves and the like, else `blocksMotion`.
    pub const fn is_solid_blocking(&self) -> bool {
        if self.never_buildable { false } else { self.blocks_motion() }
    }

    /// Whether a hand can harvest it. Stone, metal, snow, top snow and cobweb need the right tool.
    pub const fn is_always_destroyable(&self) -> bool {
        self.is_always_destroyable
    }

    /// 0: a piston pushes it; 1: a piston breaks it; 2: it stops a piston.
    pub const fn get_piston_reaction(&self) -> i32 {
        self.piston_reaction
    }
}

use material_tint as t;

pub static AIR: Material = gas::new(0, "air", &t::AIR);
pub static GRASS: Material = Material::new(1, "grass", &t::GRASS);
pub static DIRT: Material = Material::new(2, "dirt", &t::DIRT);
pub static WOOD: Material = Material::new(3, "wood", &t::WOOD).flammable();
pub static STONE: Material = Material::new(4, "stone", &t::STONE).not_always_destroyable();
pub static METAL: Material = Material::new(5, "metal", &t::METAL).not_always_destroyable();
pub static WATER: Material = liquid::new(6, "water", &t::WATER).set_broken_by_piston();
pub static LAVA: Material = liquid::new(7, "lava", &t::LAVA).set_broken_by_piston();
pub static LEAVES: Material =
    Material::new(8, "leaves", &t::PLANT).flammable().never_buildable().set_broken_by_piston();
pub static PLANT: Material = decoration::new(9, "plant", &t::PLANT).set_broken_by_piston();
pub static SPONGE: Material = Material::new(10, "sponge", &t::CLOTH);
pub static CLOTH: Material = Material::new(11, "cloth", &t::CLOTH).flammable();
pub static FIRE: Material = gas::new(12, "fire", &t::AIR).set_broken_by_piston();
pub static SAND: Material = Material::new(13, "sand", &t::SAND);
pub static DECORATION: Material = decoration::new(14, "decoration", &t::AIR).set_broken_by_piston();
pub static GLASS: Material = Material::new(15, "glass", &t::AIR).never_buildable();
pub static EXPLOSIVE: Material = Material::new(16, "explosive", &t::LAVA).flammable().never_buildable();
pub static CORAL: Material = Material::new(17, "coral", &t::PLANT).set_broken_by_piston();
pub static ICE: Material = Material::new(18, "ice", &t::ICE).never_buildable();
pub static TOP_SNOW: Material = decoration::new(19, "topSnow", &t::SNOW)
    .replaceable()
    .never_buildable()
    .not_always_destroyable()
    .set_broken_by_piston();
pub static SNOW: Material = Material::new(20, "snow", &t::SNOW).not_always_destroyable();
pub static CACTUS: Material = Material::new(21, "cactus", &t::PLANT).never_buildable().set_broken_by_piston();
pub static CLAY: Material = Material::new(22, "clay", &t::CLAY);
pub static VEGETABLE: Material = Material::new(23, "vegetable", &t::PLANT).set_broken_by_piston();
pub static PORTAL: Material = portal::new(24, "portal", &t::AIR).set_blocks_piston();
pub static CAKE: Material = Material::new(25, "cake", &t::AIR).set_broken_by_piston();
pub static WEB: Material = Material::new(26, "web", &t::CLOTH).not_always_destroyable().set_broken_by_piston();
pub static PISTON: Material = Material::new(27, "piston", &t::STONE).set_blocks_piston();

/// Every material, in Java's static order (index = [`Material::id`]).
pub static ALL: [&Material; 28] = [
    &AIR,
    &GRASS,
    &DIRT,
    &WOOD,
    &STONE,
    &METAL,
    &WATER,
    &LAVA,
    &LEAVES,
    &PLANT,
    &SPONGE,
    &CLOTH,
    &FIRE,
    &SAND,
    &DECORATION,
    &GLASS,
    &EXPLOSIVE,
    &CORAL,
    &ICE,
    &TOP_SNOW,
    &SNOW,
    &CACTUS,
    &CLAY,
    &VEGETABLE,
    &PORTAL,
    &CAKE,
    &WEB,
    &PISTON,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_the_static_order() {
        for (i, m) in ALL.iter().enumerate() {
            assert_eq!(m.id as usize, i, "{}", m.name);
        }
    }

    #[test]
    fn kinds_override_the_flags() {
        assert!(!AIR.is_solid() && !AIR.blocks_light() && !AIR.blocks_motion() && AIR.is_replaceable());
        assert!(WATER.is_liquid() && WATER.blocks_light() && !WATER.blocks_motion() && !WATER.is_solid());
        assert!(!PLANT.is_solid() && !PLANT.blocks_light() && !PLANT.blocks_motion() && !PLANT.is_replaceable());
        assert!(!GLASS.is_solid_blocking() && STONE.is_solid_blocking() && !DECORATION.is_solid_blocking());
        assert_eq!(PISTON.get_piston_reaction(), 2);
        assert_eq!(TOP_SNOW.get_piston_reaction(), 1);
    }
}
