//! `world.level.material.LiquidMaterial`: replaceable, broken by pistons, liquid, and neither solid nor blocking motion (it still blocks light).

use super::{Material, MaterialTint};

/// `new LiquidMaterial(tint)`.
pub(crate) const fn new(id: u8, name: &'static str, tint: &'static MaterialTint) -> Material {
    let mut m = Material::new(id, name, tint).replaceable().set_broken_by_piston();
    m.is_liquid = true;
    m.blocks_motion = false;
    m.is_solid = false;
    m
}
