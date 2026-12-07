//! `world.level.material.GasMaterial`: replaceable, and neither solid, nor blocking light or motion: air and fire.

use super::{Material, MaterialTint};

/// `new GasMaterial(tint)`.
pub(crate) const fn new(id: u8, name: &'static str, tint: &'static MaterialTint) -> Material {
    let mut m = Material::new(id, name, tint).replaceable();
    m.is_solid = false;
    m.blocks_light = false;
    m.blocks_motion = false;
    m
}
